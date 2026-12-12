//! OCCT analysis bridge — section cuts, differential geometry, minimum distance, solid validity
//! and exact B-Rep extraction (WP-18.1).
//!
//! # What this module is
//!
//! A typed Rust face over `src/analysis_ffi.cpp`. The body crosses the boundary as OCCT's own
//! `BinTools` binary B-Rep — produced by [`cadrum::Solid::write_brep`] and rebuilt by
//! `BinTools::Read` — so every answer is measured on the **real** `TopoDS_Shape` the kernel holds.
//! Nothing is re-meshed, re-sewn or approximated, and no number here is derived from a bounding
//! box or a tessellation.
//!
//! # The five answers (WP-18.2 consumes them)
//!
//! | entry point | OCCT authority | consumer |
//! |---|---|---|
//! | [`section_slice`] | `BRepAlgoAPI_Section` + `BRepGProp::LinearProperties` | `section_cut`, drawing views |
//! | [`surface_props`] | `BRepLProp_SLProps` (order 2) | `surface_analysis`, curvature continuity |
//! | [`dist_shapes`] | `BRepExtrema_DistShapeShape` | `min_distance_subshapes`, `measure --faces a,b` |
//! | [`check_solid`] | `BRepCheck_Analyzer` + shell count + `BRep_Tool::Tolerance` | import validation, healing |
//! | [`extract_brep_data`] | `BRepAdaptor_*` + `BRep_Tool::CurveOnSurface` | IGES type 126/128/144, HLR |
//!
//! # Honesty (contract D17)
//!
//! * With `has_analysis_ffi` **off** (no C++ toolchain or no `OCCT_ROOT`), every function returns an
//!   explicit `Err` naming the missing bridge. Nothing degrades to a plausible number.
//! * A payload that `BinTools::Read` cannot read is an `Err`, never "valid" or "distance 0".
//! * Curvature that OCCT reports as undefined is returned as `f64::NAN` (a caller must test
//!   `is_finite`), never as a fabricated `0.0` that would read as "flat".
//! * [`Continuity`] only claims the classes OCCT actually distinguishes: `G0`, `G1`, `G2`,
//!   `Higher` for `C3`/`CN`. `GeomAbs_G1`/`G2` and `GeomAbs_C1`/`C2` are folded because CAD cares
//!   about the geometric class.
//!
//! # Thread safety
//!
//! Every entry point holds [`crate::OcctProcessGuard`] for its whole duration, including the
//! `BinTools` write/read on either side of the C++ call, because `cadrum`'s writers are OCCT calls
//! too. The guard is re-entrant per thread, so nesting inside `OcctKernel::with_solid` is safe.

use cadrum::Solid;

/// Capacity of the error message buffer shared with the C++ bridge (bytes, NUL included).
#[cfg(all(feature = "occt", has_analysis_ffi))]
const ERROR_CAPACITY: usize = 2048;

/// Where a curve or surface sits in the `GeomAbs_*` classification, reduced to the tokens the C++
/// bridge emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveKind {
    /// No curve exists in this slot (only possible for a missing pcurve).
    None,
    /// A straight line (`GeomAbs_Line`).
    Line,
    /// A circle (`GeomAbs_Circle`).
    Circle,
    /// An ellipse (`GeomAbs_Ellipse`).
    Ellipse,
    /// A hyperbola (`GeomAbs_Hyperbola`).
    Hyperbola,
    /// A parabola (`GeomAbs_Parabola`).
    Parabola,
    /// A Bézier curve (`GeomAbs_BezierCurve`).
    Bezier,
    /// A B-spline curve, rational or not (`GeomAbs_BSplineCurve`).
    BSpline,
    /// An offset curve (`GeomAbs_OffsetCurve`).
    Offset,
    /// Anything OCCT could not classify (`GeomAbs_OtherCurve`).
    Other,
}

#[cfg_attr(not(all(feature = "occt", has_analysis_ffi)), allow(dead_code))]
impl CurveKind {
    /// Maps the C++ token. An unrecognised token becomes [`CurveKind::Other`] rather than being
    /// silently promoted to a specific class.
    fn from_token(token: &str) -> Self {
        match token {
            "none" => Self::None,
            "line" => Self::Line,
            "circle" => Self::Circle,
            "ellipse" => Self::Ellipse,
            "hyperbola" => Self::Hyperbola,
            "parabola" => Self::Parabola,
            "bezier" => Self::Bezier,
            "bspline" => Self::BSpline,
            "offset" => Self::Offset,
            _ => Self::Other,
        }
    }
}

/// Where a face's support surface sits in the `GeomAbs_SurfaceType` classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    /// An infinite plane (`GeomAbs_Plane`).
    Plane,
    /// A circular cylinder (`GeomAbs_Cylinder`).
    Cylinder,
    /// A circular cone (`GeomAbs_Cone`).
    Cone,
    /// A sphere (`GeomAbs_Sphere`).
    Sphere,
    /// A torus (`GeomAbs_Torus`).
    Torus,
    /// A Bézier surface (`GeomAbs_BezierSurface`).
    Bezier,
    /// A B-spline surface, rational or not (`GeomAbs_BSplineSurface`).
    BSpline,
    /// A surface of revolution (`GeomAbs_SurfaceOfRevolution`).
    Revolution,
    /// A surface of linear extrusion (`GeomAbs_SurfaceOfExtrusion`).
    Extrusion,
    /// An offset surface (`GeomAbs_OffsetSurface`).
    Offset,
    /// Anything OCCT could not classify (`GeomAbs_OtherSurface`).
    Other,
}

#[cfg_attr(not(all(feature = "occt", has_analysis_ffi)), allow(dead_code))]
impl SurfaceKind {
    fn from_token(token: &str) -> Self {
        match token {
            "plane" => Self::Plane,
            "cylinder" => Self::Cylinder,
            "cone" => Self::Cone,
            "sphere" => Self::Sphere,
            "torus" => Self::Torus,
            "bezier" => Self::Bezier,
            "bspline" => Self::BSpline,
            "revolution" => Self::Revolution,
            "extrusion" => Self::Extrusion,
            "offset" => Self::Offset,
            _ => Self::Other,
        }
    }
}

/// Geometric continuity class as far as OCCT distinguishes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Continuity {
    /// Positional only (`GeomAbs_C0`).
    G0,
    /// Tangent continuous (`GeomAbs_C1` or `GeomAbs_G1`).
    G1,
    /// Curvature continuous (`GeomAbs_C2` or `GeomAbs_G2`).
    G2,
    /// `C3` or analytic (`C∞`, `GeomAbs_CN`).
    Higher,
}

#[cfg_attr(not(all(feature = "occt", has_analysis_ffi)), allow(dead_code))]
impl Continuity {
    fn from_code(code: i32) -> Self {
        match code {
            0 => Self::G0,
            1 => Self::G1,
            2 => Self::G2,
            3 => Self::Higher,
            // An out-of-range code means the bridge and this enum disagree. Never over-claim
            // continuity in that situation: G0 is the only safe reading.
            _ => Self::G0,
        }
    }
}

/// One intersection edge of a section, sampled for display; the exact length lives in
/// [`SectionSlice::total_length_mm`].
#[derive(Debug, Clone, PartialEq)]
pub struct SectionSlice {
    /// Summed length of the real intersection edges in mm, from `BRepGProp::LinearProperties`
    /// (exact, not the sampled polyline).
    pub total_length_mm: f64,
    /// Number of non-degenerated intersection edges.
    pub edge_count: usize,
    /// Per-edge sampled polyline (at least two points, in mm).
    pub polylines: Vec<Vec<[f64; 3]>>,
}

/// Surface value, normal and second-order geometry at one `(u, v)` on a face.
///
/// # Sign convention (fixed by WP-18.1 FIX-A — do not re-derive it elsewhere)
///
/// Curvatures are reported **with respect to the face normal as oriented in the shape**, i.e. away
/// from material, using the engineering convention **positive on a convex (material-side) surface
/// and negative on a cavity wall**:
///
/// * [`Self::normal`] is the **material-outward** normal: it is the support surface's parametric
///   normal when the face is `TopAbs_FORWARD`, and its negation when the face is `TopAbs_REVERSED`.
/// * [`Self::max_curvature`] / [`Self::min_curvature`] are signed so that a convex body is
///   positive: a `r = 5` convex cylinder flank reports `k_max = +0.2`, `k_min = 0.0`, and the same
///   cylindrical wall bounding a **cavity** reports `k_max = 0.0`, `k_min = -0.2`. The cavity's
///   negative sign comes from the face orientation alone — there is no "inner wall" special case.
/// * Toggling a face's `TopAbs_Orientation` toggles every curvature sign (and the normal), which
///   `curvature_sign_follows_the_face_orientation` pins down.
/// * `H = (k_max + k_min) / 2` and `K = k_max * k_min` hold under this convention, unchanged.
///
/// Concretely: `H` and the curvature pair are curvature w.r.t. the **material-inward** normal,
/// while [`Self::normal`] is the material-outward one. That is the standard engineering pairing
/// (convex = positive); it is one negation away from OCCT's raw `BRepLProp_SLProps` numbers, which
/// are signed against the support surface's own parameterisation.
///
/// # What `NaN` means (and what it does not)
///
/// `NaN` in [`Self::gaussian_curvature`], [`Self::mean_curvature`], [`Self::max_curvature`],
/// [`Self::min_curvature`] (and in both principal directions) means **the normal is defined at this
/// point but the curvature is not**. A caller must test `is_finite` / `is_nan` and must never treat
/// it as `0.0`: zero is a real answer (a flat point, or the axial direction of a cylinder), so
/// folding `NaN` into `0.0` would turn "unknown" into "flat".
///
/// The two failures are deliberately different:
///
/// | answer | meaning |
/// |---|---|
/// | `Ok` + finite curvatures | the point has a normal and a curvature |
/// | `Ok` + `NaN` curvatures, [`Self::point_continuity`] `= G1` | normal defined, curvature not (e.g. a parameter band adjacent to a cone apex, where OCCT refuses `|D1|` as below `Precision::Confusion()`) |
/// | `Err` naming the normal | not even the normal is defined (e.g. exactly at the cone apex), so there is nothing to report |
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceProps {
    /// The evaluated point in mm.
    pub point: [f64; 3],
    /// The unit surface normal (the surface's own orientation, not the face's).
    pub normal: [f64; 3],
    /// Gaussian curvature `K = k_max * k_min`, or `NaN` when OCCT reports no curvature.
    pub gaussian_curvature: f64,
    /// Mean curvature `H = (k_max + k_min) / 2`, or `NaN` when undefined.
    pub mean_curvature: f64,
    /// Largest principal curvature, or `NaN` when undefined.
    pub max_curvature: f64,
    /// Smallest principal curvature, or `NaN` when undefined.
    pub min_curvature: f64,
    /// Principal direction of [`Self::max_curvature`], or `NaN` components when undefined.
    pub max_direction: [f64; 3],
    /// Principal direction of [`Self::min_curvature`], or `NaN` components when undefined.
    pub min_direction: [f64; 3],
    /// Continuity implied by what is *defined at this point*: `G0` if only the value exists,
    /// `G1` if the normal exists, `G2` once the curvature exists.
    pub point_continuity: Continuity,
    /// Continuity of the face's support surface away from the point (`Geom_Surface::Continuity`).
    pub surface_continuity: Continuity,
}

/// The closest pair between two bodies.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeDistance {
    /// Minimum distance in mm.
    pub distance_mm: f64,
    /// Closest point on the first body, in mm.
    pub point_a: [f64; 3],
    /// Closest point on the second body, in mm.
    pub point_b: [f64; 3],
    /// How many equally-close pairs `BRepExtrema_DistShapeShape` reported (>= 1).
    pub solution_count: usize,
}

/// What `BRepCheck_Analyzer` and the topology counters say about a body.
#[derive(Debug, Clone, PartialEq)]
pub struct SolidCheck {
    /// `BRepCheck_Analyzer::IsValid` on the whole shape.
    pub is_valid: bool,
    /// `BRepCheck_Analyzer::Status` as OCCT's own name (e.g. `"no_error"`, `"not_closed"`).
    pub status: String,
    /// `TopAbs_SOLID` children of the payload.
    pub solid_count: usize,
    /// `TopAbs_SHELL` children of the payload.
    pub shell_count: usize,
    /// Faces anywhere in the payload.
    pub face_count: usize,
    /// Edges anywhere in the payload.
    pub edge_count: usize,
    /// Vertices anywhere in the payload.
    pub vertex_count: usize,
    /// Smallest finite positive `BRep_Tool::Tolerance` over faces, edges and vertices, in mm.
    pub min_tolerance_mm: f64,
    /// Largest finite positive `BRep_Tool::Tolerance` over faces, edges and vertices, in mm.
    pub max_tolerance_mm: f64,
}

/// One edge of a face wire, in the face's parameter space as well as in 3D.
#[derive(Debug, Clone, PartialEq)]
pub struct BrepLoopEdge {
    /// Index into [`BrepData::edges`] of the corresponding 3D edge.
    pub edge_index: usize,
    /// Classification of the edge's 3D curve.
    pub curve: CurveKind,
    /// Classification of the edge's 2D pcurve on this face (`None` when OCCT stores no pcurve).
    pub pcurve: CurveKind,
    /// `true` when the edge runs opposite to the wire's traversal direction.
    pub reversed: bool,
    /// The edge's **maximum** continuity (`BRep_Tool::MaxContinuity`): the best regularity OCCT
    /// stores for this edge across all surface pairs sharing it.
    ///
    /// This is deliberately **not** "the edge's continuity within this particular face". OCCT 8
    /// removed the `Continuity(edge, face, shape)` overload; adding a per-face / per-face-pair
    /// dimension would change this report's shape, so it is out of scope here (WP-18.1 FIX-B) and
    /// belongs to the WP-21.1 evaluation.
    pub continuity: Continuity,
}

/// One wire of a face: the outer boundary or one of its inner (hole) boundaries.
#[derive(Debug, Clone, PartialEq)]
pub struct BrepWire {
    /// `true` for the outer wire, `false` for an inner (hole) wire.
    pub outer: bool,
    /// The wire's edges in traversal order.
    pub edges: Vec<BrepLoopEdge>,
}

/// One face of the reported B-Rep.
#[derive(Debug, Clone, PartialEq)]
pub struct BrepFace {
    /// 1-based face index in `TopExp::MapShapes` order (the same namespace
    /// [`surface_props`] uses).
    pub index: u32,
    /// The face's support surface class.
    pub surface: SurfaceKind,
    /// `Geom_BSplineSurface::UDegree` (0 for non-B-spline surfaces).
    pub degree_u: u32,
    /// `Geom_BSplineSurface::VDegree` (0 for non-B-spline surfaces).
    pub degree_v: u32,
    /// `true` when the B-spline surface carries weights.
    pub rational: bool,
    /// Lower `u` bound of the face's parametric bounds.
    pub u_min: f64,
    /// Lower `v` bound of the face's parametric bounds.
    pub v_min: f64,
    /// Upper `u` bound of the face's parametric bounds.
    pub u_max: f64,
    /// Upper `v` bound of the face's parametric bounds.
    pub v_max: f64,
    /// Continuity of the support surface (`Geom_Surface::Continuity`).
    pub surface_continuity: Continuity,
    /// The face's wires; exactly one of them is the outer wire of a valid face.
    pub wires: Vec<BrepWire>,
}

impl BrepFace {
    /// How many inner (hole) wires the face carries.
    pub fn inner_wire_count(&self) -> usize {
        self.wires.iter().filter(|wire| !wire.outer).count()
    }

    /// The outer wire, when the face has one.
    pub fn outer_wire(&self) -> Option<&BrepWire> {
        self.wires.iter().find(|wire| wire.outer)
    }
}

/// One 3D edge of the reported B-Rep.
#[derive(Debug, Clone, PartialEq)]
pub struct BrepEdge {
    /// 1-based edge index in `TopExp::MapShapes` order.
    pub index: u32,
    /// Classification of the 3D curve.
    pub curve: CurveKind,
    /// Curve degree: the B-spline degree for a `BSpline` curve, `1` for a line, `2` for a conic
    /// (the degree of its exact rational-quadratic form — what IGES type 126 would need), and `0`
    /// when OCCT's curve type carries no degree (`Bezier`, `Offset`, `Other`).
    pub degree: u32,
    /// `true` when the stored OCCT curve itself carries weights (i.e. it really is a rational
    /// B-spline). A conic reports `false` here even though its B-spline form would be rational:
    /// the flag describes what OCCT holds, not what a conversion would produce.
    pub rational: bool,
    /// Edge length in mm from `BRepGProp::LinearProperties`.
    pub length_mm: f64,
    /// How many adjacent faces carry a 2D pcurve for this edge (0..=2 for a manifold body).
    pub pcurve_face_count: usize,
}

/// The whole B-Rep report: faces, edges and the topology counters.
#[derive(Debug, Clone, PartialEq)]
pub struct BrepData {
    /// Faces in `TopExp` order.
    pub faces: Vec<BrepFace>,
    /// 3D edges in `TopExp` order.
    pub edges: Vec<BrepEdge>,
    /// `TopAbs_SHELL` children of the payload.
    pub shell_count: usize,
    /// `TopAbs_SOLID` children of the payload.
    pub solid_count: usize,
}

impl BrepData {
    /// Faces whose support surface is a B-spline surface (the IGES type 128 population).
    pub fn bspline_faces(&self) -> impl Iterator<Item = &BrepFace> {
        self.faces.iter().filter(|face| face.surface == SurfaceKind::BSpline)
    }

    /// Faces carrying at least one inner (hole) wire (the IGES type 144 inner-loop population).
    pub fn faces_with_inner_wires(&self) -> impl Iterator<Item = &BrepFace> {
        self.faces.iter().filter(|face| face.inner_wire_count() > 0)
    }
}

/// A body recovered from a `BinTools` payload, with the counts that must survive the round trip.
#[derive(Debug, Clone)]
pub struct DecodedBrep {
    /// The decoded body.
    pub solid: Solid,
    /// Faces of the decoded body.
    pub face_count: usize,
    /// Edges of the decoded body.
    pub edge_count: usize,
    /// Enclosed volume of the decoded body in mm³.
    pub volume_mm3: f64,
}

// ---------------------------------------------------------------------------------------------
// The C ABI mirrored from `src/analysis_ffi.cpp`. Every function returns 0 on success; a non-zero
// code means the out-parameters were not written and `err` holds the reason.
// ---------------------------------------------------------------------------------------------
#[cfg(all(feature = "occt", has_analysis_ffi))]
mod ffi {
    use std::os::raw::c_char;

    extern "C" {
        pub fn aether_occt_section_slice(
            brep: *const u8,
            brep_len: usize,
            origin: *const f64,
            normal: *const f64,
            out_length_mm: *mut f64,
            out_edge_count: *mut i32,
            out_polyline: *mut *mut f64,
            out_polyline_len: *mut usize,
            err: *mut c_char,
            err_cap: usize,
        ) -> i32;

        pub fn aether_occt_surface_props(
            brep: *const u8,
            brep_len: usize,
            face_index: i32,
            u: f64,
            v: f64,
            out_point: *mut f64,
            out_normal: *mut f64,
            out_gaussian: *mut f64,
            out_mean: *mut f64,
            out_max_curvature: *mut f64,
            out_min_curvature: *mut f64,
            out_max_direction: *mut f64,
            out_min_direction: *mut f64,
            out_point_continuity: *mut i32,
            out_surface_continuity: *mut i32,
            err: *mut c_char,
            err_cap: usize,
        ) -> i32;

        pub fn aether_occt_dist_shapes(
            brep_a: *const u8,
            len_a: usize,
            brep_b: *const u8,
            len_b: usize,
            out_distance: *mut f64,
            out_point_a: *mut f64,
            out_point_b: *mut f64,
            out_solution_count: *mut i32,
            err: *mut c_char,
            err_cap: usize,
        ) -> i32;

        pub fn aether_occt_check_solid(
            brep: *const u8,
            brep_len: usize,
            out_is_valid: *mut i32,
            out_status: *mut c_char,
            status_cap: usize,
            out_solid_count: *mut i32,
            out_shell_count: *mut i32,
            out_face_count: *mut i32,
            out_edge_count: *mut i32,
            out_vertex_count: *mut i32,
            out_min_tolerance: *mut f64,
            out_max_tolerance: *mut f64,
            err: *mut c_char,
            err_cap: usize,
        ) -> i32;

        pub fn aether_occt_extract_brep_data(
            brep: *const u8,
            brep_len: usize,
            out_text: *mut *mut c_char,
            out_text_len: *mut usize,
            err: *mut c_char,
            err_cap: usize,
        ) -> i32;

        pub fn aether_occt_free(bytes: *mut std::ffi::c_void);
    }
}

/// Runs one bridge call, turning a non-zero status into an `Err` that names `operation`.
///
/// The C side only writes its out-parameters on the success path, so a caller that receives an
/// `Err` can ignore every out-parameter it passed. A silent failure (empty message) still produces
/// a message: a status code with no text must never look like success.
#[cfg(all(feature = "occt", has_analysis_ffi))]
fn call_bridge(operation: &str, call: impl FnOnce(*mut std::os::raw::c_char, usize) -> i32) -> Result<(), String> {
    let mut buffer = vec![0 as std::os::raw::c_char; ERROR_CAPACITY];
    let status = call(buffer.as_mut_ptr(), buffer.len());
    if status == 0 {
        return Ok(());
    }
    let text: String = buffer
        .iter()
        .take_while(|byte| **byte != 0)
        .map(|byte| *byte as u8 as char)
        .collect();
    if text.trim().is_empty() {
        Err(format!(
            "{operation}: the OCCT analysis bridge failed with status {status} and reported no message"
        ))
    } else {
        Err(format!("{operation}: {text}"))
    }
}

// ---------------------------------------------------------------------------------------------
// Public API.
// ---------------------------------------------------------------------------------------------

/// Serialises `solid` into the `BinTools` payload the bridge reads.
///
/// This is `cadrum::Solid::write_brep`, i.e. `BinTools::Write` of a single-solid compound: OCCT's
/// own lossless binary B-Rep, not a STEP approximation. The guard is held because the writer is an
/// OCCT call.
pub fn encode_brep(solid: &Solid) -> Result<Vec<u8>, String> {
    let _occt = crate::OcctProcessGuard::acquire();
    let mut bytes = Vec::new();
    Solid::write_brep(std::iter::once(solid), &mut bytes)
        .map_err(|error| format!("encode_brep: BinTools::Write failed: {error}"))?;
    if bytes.is_empty() {
        return Err("encode_brep: BinTools::Write produced an empty payload".into());
    }
    Ok(bytes)
}

/// Rebuilds a body from a `BinTools` payload (`BinTools::Read` through `cadrum`).
///
/// Exactly one solid must come back; a payload that yields none or several is an `Err` (the trait
/// contract returns a single body).
pub fn decode_brep(bytes: &[u8]) -> Result<DecodedBrep, String> {
    if bytes.is_empty() {
        return Err("decode_brep: the B-Rep payload is empty (0 bytes)".into());
    }
    let _occt = crate::OcctProcessGuard::acquire();
    let mut cursor = std::io::Cursor::new(bytes);
    let mut solids =
        Solid::read_brep(&mut cursor).map_err(|error| format!("decode_brep: BinTools::Read failed: {error}"))?;
    match solids.len() {
        1 => {
            let solid = solids.remove(0);
            let face_count = solid.iter_face().count();
            let edge_count = solid.iter_edge().count();
            let volume_mm3 = solid.volume();
            Ok(DecodedBrep {
                solid,
                face_count,
                edge_count,
                volume_mm3,
            })
        }
        0 => Err("decode_brep: the payload decoded to no solid".into()),
        count => Err(format!(
            "decode_brep: the payload decoded to {count} solids; the bridge returns a single body"
        )),
    }
}

/// Cuts `brep` with the plane through `origin` with direction `normal`.
///
/// The plane normal must be finite and non-zero and the origin finite; both are checked here so
/// the failure names the offending input instead of surfacing as an OCCT exception.
#[cfg(not(all(feature = "occt", has_analysis_ffi)))]
pub fn section_slice(_brep: &[u8], _origin: [f64; 3], _normal: [f64; 3]) -> Result<SectionSlice, String> {
    Err(unsupported("section_slice"))
}

#[cfg(all(feature = "occt", has_analysis_ffi))]
pub fn section_slice(brep: &[u8], origin: [f64; 3], normal: [f64; 3]) -> Result<SectionSlice, String> {
    if !origin.iter().all(|value| value.is_finite()) {
        return Err(format!(
            "section_slice: the plane origin must be finite, got {origin:?}"
        ));
    }
    if !normal.iter().all(|value| value.is_finite()) {
        return Err(format!(
            "section_slice: the plane normal must be finite, got {normal:?}"
        ));
    }
    let magnitude = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if magnitude <= 0.0 {
        return Err(format!(
            "section_slice: the plane normal has zero length ({normal:?}), so it defines no plane"
        ));
    }
    let _occt = crate::OcctProcessGuard::acquire();

    let mut length_mm = 0.0_f64;
    let mut edge_count = 0_i32;
    let mut polyline: *mut f64 = std::ptr::null_mut();
    let mut polyline_len = 0_usize;
    call_bridge("section_slice", |err, err_cap| unsafe {
        ffi::aether_occt_section_slice(
            brep.as_ptr(),
            brep.len(),
            origin.as_ptr(),
            normal.as_ptr(),
            &mut length_mm,
            &mut edge_count,
            &mut polyline,
            &mut polyline_len,
            err,
            err_cap,
        )
    })?;

    // The buffer is `malloc`-ed in C++ and owned here from this point on.
    let flat: &[f64] = if polyline.is_null() || polyline_len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(polyline, polyline_len) }
    };
    let mut polylines = Vec::new();
    let mut cursor = 0_usize;
    while cursor < flat.len() {
        let count = flat[cursor] as usize;
        cursor += 1;
        if count == 0 || cursor + count * 3 > flat.len() {
            unsafe { ffi::aether_occt_free(polyline.cast()) };
            return Err(format!(
                "section_slice: the sample buffer is malformed (edge at {cursor} declares {count} points, \
                 {} doubles remain)",
                flat.len().saturating_sub(cursor)
            ));
        }
        let mut points = Vec::with_capacity(count);
        for _ in 0..count {
            points.push([flat[cursor], flat[cursor + 1], flat[cursor + 2]]);
            cursor += 3;
        }
        polylines.push(points);
    }
    if !polyline.is_null() {
        unsafe { ffi::aether_occt_free(polyline.cast()) };
    }
    if polylines.len() != edge_count.max(0) as usize {
        return Err(format!(
            "section_slice: the bridge counts {edge_count} intersection edges but returned {} polylines",
            polylines.len()
        ));
    }

    Ok(SectionSlice {
        total_length_mm: length_mm,
        edge_count: edge_count.max(0) as usize,
        polylines,
    })
}

/// Surface value, normal and second-order geometry at `(u, v)` on face `face_index`.
#[cfg(not(all(feature = "occt", has_analysis_ffi)))]
pub fn surface_props(_brep: &[u8], _face_index: u32, _u: f64, _v: f64) -> Result<SurfaceProps, String> {
    Err(unsupported("surface_props"))
}

#[cfg(all(feature = "occt", has_analysis_ffi))]
pub fn surface_props(brep: &[u8], face_index: u32, u: f64, v: f64) -> Result<SurfaceProps, String> {
    if face_index == 0 {
        return Err("surface_props: face_index is 1-based and must be >= 1".into());
    }
    if !u.is_finite() || !v.is_finite() {
        return Err(format!(
            "surface_props: the parameters must be finite, got (u={u}, v={v})"
        ));
    }
    let _occt = crate::OcctProcessGuard::acquire();

    let mut point = [0.0_f64; 3];
    let mut normal = [0.0_f64; 3];
    let mut gaussian = f64::NAN;
    let mut mean = f64::NAN;
    let mut max_curvature = f64::NAN;
    let mut min_curvature = f64::NAN;
    let mut max_direction = [f64::NAN; 3];
    let mut min_direction = [f64::NAN; 3];
    let mut point_continuity = 0_i32;
    let mut surface_continuity = 0_i32;
    call_bridge("surface_props", |err, err_cap| unsafe {
        ffi::aether_occt_surface_props(
            brep.as_ptr(),
            brep.len(),
            face_index as i32,
            u,
            v,
            point.as_mut_ptr(),
            normal.as_mut_ptr(),
            &mut gaussian,
            &mut mean,
            &mut max_curvature,
            &mut min_curvature,
            max_direction.as_mut_ptr(),
            min_direction.as_mut_ptr(),
            &mut point_continuity,
            &mut surface_continuity,
            err,
            err_cap,
        )
    })?;

    Ok(SurfaceProps {
        point,
        normal,
        gaussian_curvature: gaussian,
        mean_curvature: mean,
        max_curvature,
        min_curvature,
        max_direction,
        min_direction,
        point_continuity: Continuity::from_code(point_continuity),
        surface_continuity: Continuity::from_code(surface_continuity),
    })
}

/// Minimum distance between two bodies.
#[cfg(not(all(feature = "occt", has_analysis_ffi)))]
pub fn dist_shapes(_a: &[u8], _b: &[u8]) -> Result<ShapeDistance, String> {
    Err(unsupported("dist_shapes"))
}

#[cfg(all(feature = "occt", has_analysis_ffi))]
pub fn dist_shapes(a: &[u8], b: &[u8]) -> Result<ShapeDistance, String> {
    let _occt = crate::OcctProcessGuard::acquire();

    let mut distance = 0.0_f64;
    let mut point_a = [0.0_f64; 3];
    let mut point_b = [0.0_f64; 3];
    let mut solution_count = 0_i32;
    call_bridge("dist_shapes", |err, err_cap| unsafe {
        ffi::aether_occt_dist_shapes(
            a.as_ptr(),
            a.len(),
            b.as_ptr(),
            b.len(),
            &mut distance,
            point_a.as_mut_ptr(),
            point_b.as_mut_ptr(),
            &mut solution_count,
            err,
            err_cap,
        )
    })?;

    if solution_count < 1 {
        return Err(format!(
            "dist_shapes: the bridge returned {solution_count} closest pairs; a solved distance needs at least one"
        ));
    }
    Ok(ShapeDistance {
        distance_mm: distance,
        point_a,
        point_b,
        solution_count: solution_count as usize,
    })
}

/// `BRepCheck_Analyzer`, the topology counters and the tolerance range of `brep`.
#[cfg(not(all(feature = "occt", has_analysis_ffi)))]
pub fn check_solid(_brep: &[u8]) -> Result<SolidCheck, String> {
    Err(unsupported("check_solid"))
}

#[cfg(all(feature = "occt", has_analysis_ffi))]
pub fn check_solid(brep: &[u8]) -> Result<SolidCheck, String> {
    let _occt = crate::OcctProcessGuard::acquire();

    let mut is_valid = 0_i32;
    let mut status_buffer = vec![0 as std::os::raw::c_char; ERROR_CAPACITY];
    let mut solid_count = 0_i32;
    let mut shell_count = 0_i32;
    let mut face_count = 0_i32;
    let mut edge_count = 0_i32;
    let mut vertex_count = 0_i32;
    let mut min_tolerance = 0.0_f64;
    let mut max_tolerance = 0.0_f64;
    call_bridge("check_solid", |err, err_cap| unsafe {
        ffi::aether_occt_check_solid(
            brep.as_ptr(),
            brep.len(),
            &mut is_valid,
            status_buffer.as_mut_ptr(),
            status_buffer.len(),
            &mut solid_count,
            &mut shell_count,
            &mut face_count,
            &mut edge_count,
            &mut vertex_count,
            &mut min_tolerance,
            &mut max_tolerance,
            err,
            err_cap,
        )
    })?;

    let status: String = status_buffer
        .iter()
        .take_while(|byte| **byte != 0)
        .map(|byte| *byte as u8 as char)
        .collect();
    if !min_tolerance.is_finite() || !max_tolerance.is_finite() || min_tolerance <= 0.0 {
        return Err(format!(
            "check_solid: the bridge returned an unusable tolerance range [{min_tolerance}, {max_tolerance}]"
        ));
    }
    Ok(SolidCheck {
        is_valid: is_valid != 0,
        status,
        solid_count: solid_count.max(0) as usize,
        shell_count: shell_count.max(0) as usize,
        face_count: face_count.max(0) as usize,
        edge_count: edge_count.max(0) as usize,
        vertex_count: vertex_count.max(0) as usize,
        min_tolerance_mm: min_tolerance,
        max_tolerance_mm: max_tolerance,
    })
}

/// Full B-Rep report: faces, edges, loops, pcurves and the analytic/B-spline classification.
#[cfg(not(all(feature = "occt", has_analysis_ffi)))]
pub fn extract_brep_data(_brep: &[u8]) -> Result<BrepData, String> {
    Err(unsupported("extract_brep_data"))
}

#[cfg(all(feature = "occt", has_analysis_ffi))]
pub fn extract_brep_data(brep: &[u8]) -> Result<BrepData, String> {
    let _occt = crate::OcctProcessGuard::acquire();

    let mut text: *mut std::os::raw::c_char = std::ptr::null_mut();
    let mut text_len = 0_usize;
    call_bridge("extract_brep_data", |err, err_cap| unsafe {
        ffi::aether_occt_extract_brep_data(brep.as_ptr(), brep.len(), &mut text, &mut text_len, err, err_cap)
    })?;

    if text.is_null() || text_len == 0 {
        return Err("extract_brep_data: the bridge returned an empty report".into());
    }
    let bytes = unsafe { std::slice::from_raw_parts(text as *const u8, text_len) };
    let report = String::from_utf8(bytes.to_vec()).map_err(|error| {
        unsafe { ffi::aether_occt_free(text.cast()) };
        format!("extract_brep_data: the report is not valid UTF-8: {error}")
    });
    unsafe { ffi::aether_occt_free(text.cast()) };
    parse_brep_report(&report?)
}

/// The message every entry point returns when the native bridge was not compiled in.
#[cfg_attr(all(feature = "occt", has_analysis_ffi), allow(dead_code))]
fn unsupported(operation: &str) -> String {
    format!(
        "{operation}: the OCCT analysis bridge is not available in this build (compiled without \
         `has_analysis_ffi`, i.e. no C++ compiler or no OCCT_ROOT was found); this backend refuses \
         instead of answering with a placeholder"
    )
}

// ---------------------------------------------------------------------------------------------
// Report parsing. The C++ side emits a line-oriented format on purpose: the crate has no JSON
// dependency and adding one is outside this task's write scope, so a five-token-per-row grammar
// with `%.17g` numbers is both exact and dependency-free.
// ---------------------------------------------------------------------------------------------

/// Parses the `# aether-brep-data v1` report emitted by `aether_occt_extract_brep_data`.
#[cfg_attr(not(all(feature = "occt", has_analysis_ffi)), allow(dead_code))]
fn parse_brep_report(report: &str) -> Result<BrepData, String> {
    let mut faces: Vec<BrepFace> = Vec::new();
    let mut edges: Vec<BrepEdge> = Vec::new();
    let mut shell_count = 0_usize;
    let mut solid_count = 0_usize;
    let mut declared_faces: Option<usize> = None;
    let mut declared_edges: Option<usize> = None;
    let mut saw_header = false;

    for (line_number, line) in report.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("# ") {
            if rest.trim() == "aether-brep-data v1" {
                saw_header = true;
            }
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let bad = |what: &str| {
            format!(
                "extract_brep_data: line {} is malformed ({what}): {line}",
                line_number + 1
            )
        };
        let number = |index: usize| -> Result<f64, String> {
            fields
                .get(index)
                .ok_or_else(|| bad("missing field"))?
                .parse::<f64>()
                .map_err(|_| bad("field is not a number"))
        };
        let unsigned = |index: usize| -> Result<usize, String> {
            fields
                .get(index)
                .ok_or_else(|| bad("missing field"))?
                .parse::<usize>()
                .map_err(|_| bad("field is not a non-negative integer"))
        };
        let token =
            |index: usize| -> Result<&str, String> { fields.get(index).copied().ok_or_else(|| bad("missing field")) };

        match fields.first().copied() {
            Some("C") => {
                declared_faces = Some(unsigned(1)?);
                declared_edges = Some(unsigned(2)?);
                shell_count = unsigned(3)?;
                solid_count = unsigned(4)?;
            }
            Some("F") => {
                faces.push(BrepFace {
                    index: unsigned(1)? as u32,
                    surface: SurfaceKind::from_token(token(2)?),
                    degree_u: unsigned(3)? as u32,
                    degree_v: unsigned(4)? as u32,
                    rational: unsigned(5)? != 0,
                    u_min: number(6)?,
                    v_min: number(7)?,
                    u_max: number(8)?,
                    v_max: number(9)?,
                    surface_continuity: Continuity::from_code(unsigned(10)? as i32),
                    wires: Vec::new(),
                });
            }
            Some("W") => {
                let face_index = unsigned(1)?;
                let outer = unsigned(3)? != 0;
                // `W` always follows its own `F` row in the report, but a bridge regression must not
                // silently attach a wire to the wrong face.
                let face = faces
                    .last_mut()
                    .ok_or_else(|| bad("a wire row arrived before any face row"))?;
                if face.index as usize != face_index {
                    return Err(bad("a wire row names a different face than the preceding face row"));
                }
                face.wires.push(BrepWire {
                    outer,
                    edges: Vec::new(),
                });
            }
            Some("L") => {
                let face_index = unsigned(1)?;
                let loop_edge = BrepLoopEdge {
                    edge_index: unsigned(3)?,
                    curve: CurveKind::from_token(token(4)?),
                    pcurve: CurveKind::from_token(token(5)?),
                    reversed: unsigned(6)? != 0,
                    continuity: Continuity::from_code(unsigned(7)? as i32),
                };
                let face = faces
                    .last_mut()
                    .ok_or_else(|| bad("a loop-edge row arrived before any face row"))?;
                if face.index as usize != face_index {
                    return Err(bad(
                        "a loop-edge row names a different face than the preceding face row",
                    ));
                }
                let wire = face
                    .wires
                    .last_mut()
                    .ok_or_else(|| bad("a loop-edge row arrived before any wire row"))?;
                wire.edges.push(loop_edge);
            }
            Some("E") => {
                let index = unsigned(1)?;
                let degree = unsigned(3)? as u32;
                let rational = unsigned(4)? != 0;
                let length_mm = number(5)?;
                let curve = CurveKind::from_token(token(2)?);
                edges.push(BrepEdge {
                    index: index as u32,
                    curve,
                    degree,
                    rational,
                    length_mm,
                    pcurve_face_count: 0,
                });
            }
            Some(other) => return Err(bad(&format!("unknown record type '{other}'"))),
            None => {}
        }
    }

    if !saw_header {
        return Err("extract_brep_data: the report does not start with the '# aether-brep-data v1' header".into());
    }
    let declared_faces = declared_faces.ok_or_else(|| "extract_brep_data: the report has no C record".to_string())?;
    let declared_edges = declared_edges.ok_or_else(|| "extract_brep_data: the report has no C record".to_string())?;
    if faces.len() != declared_faces {
        return Err(format!(
            "extract_brep_data: the report declares {declared_faces} faces but carries {}",
            faces.len()
        ));
    }
    if edges.len() != declared_edges {
        return Err(format!(
            "extract_brep_data: the report declares {declared_edges} edges but carries {}",
            edges.len()
        ));
    }

    // Fill the pcurve coverage now that every face is known: an edge's pcurve count is how many
    // faces stored a 2D curve for it, which is what the IGES type 144 writer needs.
    let mut pcurve_counts = vec![0_usize; edges.len() + 1];
    for face in &faces {
        for wire in &face.wires {
            for loop_edge in &wire.edges {
                if loop_edge.pcurve != CurveKind::None && loop_edge.edge_index < pcurve_counts.len() {
                    pcurve_counts[loop_edge.edge_index] += 1;
                }
            }
        }
    }
    for edge in &mut edges {
        edge.pcurve_face_count = pcurve_counts.get(edge.index as usize).copied().unwrap_or(0);
    }

    Ok(BrepData {
        faces,
        edges,
        shell_count,
        solid_count,
    })
}
