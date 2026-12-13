use aether_contracts::{
    AccuracyContract, AccuracyUnit, ConstructiveOpKind, ConstructiveStepSnapshot, EdgeMetadataContract,
    FaceMetadataContract, GeometryKernelTrait, MaterialDensitySource, RepresentationHonesty, RepresentationKind,
    SelfHealingWarningContract, SemanticSelectorContract, SolidMetricsContract, SourceSpanContract,
    TessellatedSolidContract, DEFAULT_MATERIAL_DENSITY_KG_M3,
};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use crate::brep::{
    boolean_brep, extrude_polygon_brep, make_box_brep, make_cone_brep, make_cylinder_brep, make_sphere_brep,
    make_torus_brep, tessellate_brep_solid, to_edge_metadata, to_face_metadata, BRepSolid,
};
use crate::exact_boolean::{boolean_exact_brep, extrude_polygon_exact};
use crate::exact_brep::{ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D};
use crate::exact_features::{
    loft_sections_brep, mirror_brep_solid, revolve_profile_brep, rotate_brep_solid, scale_brep_solid,
    sweep_profile_brep, translate_brep_solid,
};
use crate::exact_tessellator::{
    tessellate_exact_brep_to_solid, tessellate_exact_brep_with_facet_tolerance, FacetTolerance, FacetToleranceReport,
};
use crate::healing::{apply_chamfer_geometry, apply_fillet_with_self_healing_report, apply_shell_with_self_healing};
use crate::selector::evaluate_selector;
use crate::step_io::StepPart21Writer;
use crate::step_parser::StepPart21Parser;

#[derive(Debug, Clone)]
pub struct StoredSolidState {
    pub solid: BRepSolid,
    pub ghost: Option<BRepSolid>,
    pub volume_before_mm3: f64,
    pub execution_time_ms: f64,
    pub warning: Option<SelfHealingWarningContract>,
}

// ---------------------------------------------------------------------------
// S02/S15: reject degenerate bodies at the construction / boolean boundary.
//
// Before this gate the kernel answered every one of these with an Ok handle, and the STEP writer
// turned the worst ones into small but legal-looking files (the audited 1,801 B empty
// `FACETED_BREP`): a box with `dx = 0` / `dx = -10` (volume 0 / −1000), a zero-radius cylinder
// (0 faces), an extrusion with a negative distance (volume −4000), a self-intersecting profile
// (volume 0), and a boolean whose result is empty or a zero-gap contact. The rule enforced here:
// **a body with no enclosed positive finite volume is not a body** — refuse with the offending
// parameter, edge index and coordinates instead of handing the caller a body-shaped lie.
//
// The "is it a body" volume threshold is **single-sourced** in
// `crate::step_io::min_solid_volume_mm3()` so the construction/boolean gate here and the STEP
// export precondition in the writer cannot diverge (configurable via
// `AETHER_MIN_SOLID_VOLUME_MM3`). It is a *volume* threshold, not a gap-distance tolerance:
// a zero-gap contact is refused because the boolean result encloses ~0 mm³.
// ---------------------------------------------------------------------------

/// S15/WP-S7: marker for **invalid-argument / validation** refusals in the kernel's string-error API.
///
/// `GeometryKernelTrait` returns `Result<u64, String>`, so a refused *request* (non-positive extent,
/// degenerate profile) and a backend *capability* failure (unsupported operation) are both plain
/// strings. `AutoKernel` may retry a capability failure on the OCCT backend, but it must never retry
/// a validation refusal: the second backend cannot turn `dx = -10` into a valid solid, and the retry
/// hides the real reason (the audited S15 defect was exactly `box(dx = -10)` coming back `200` with
/// volume **+1000** on the OCCT route). Validation refusals are therefore tagged with this marker;
/// `AutoKernel::create_box` / `create_cylinder` return the tagged reason to the caller instead of
/// falling back. The marker stays internal: the router strips it before the error reaches a user.
pub const INVALID_ARGUMENT_MARKER: &str = "INVALID_ARGUMENT: ";

/// Tag a validation refusal with [`INVALID_ARGUMENT_MARKER`].
pub fn invalid_argument(reason: impl std::fmt::Display) -> String {
    format!("{INVALID_ARGUMENT_MARKER}{reason}")
}

/// `true` when `error` is a tagged validation refusal (not a backend-capability failure).
pub fn is_invalid_argument(error: &str) -> bool {
    error.starts_with(INVALID_ARGUMENT_MARKER)
}

/// The user-facing text of a tagged validation refusal (marker stripped).
pub fn invalid_argument_reason(error: &str) -> String {
    error.strip_prefix(INVALID_ARGUMENT_MARKER).unwrap_or(error).to_string()
}

/// Segment–segment intersection in the profile plane; `Some(point)` when the two closed segments
/// meet or cross (endpoints included).
fn profile_segments_intersection(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> Option<[f64; 2]> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() <= 1e-12 {
        // Parallel/collinear: a non-adjacent collinear overlap is reported separately as a
        // coincident-vertex/pinched profile, never silently accepted.
        return None;
    }
    let ac = [c[0] - a[0], c[1] - a[1]];
    let t = (ac[0] * s[1] - ac[1] * s[0]) / denom;
    let u = (ac[0] * r[1] - ac[1] * r[0]) / denom;
    const TOUCH_EPS: f64 = 1e-9;
    if (-TOUCH_EPS..=1.0 + TOUCH_EPS).contains(&t) && (-TOUCH_EPS..=1.0 + TOUCH_EPS).contains(&u) {
        Some([a[0] + t * r[0], a[1] + t * r[1]])
    } else {
        None
    }
}

/// Validate a closed 2-D profile before it becomes an extrusion/revolve:
/// at least 3 finite vertices, every edge has length > 0, non-zero enclosed area, no coincident
/// non-adjacent vertices and no self-intersection. Errors name the edge/vertex indices and the
/// position so the caller can point at the offending sketch geometry.
fn validate_profile_2d(stage: &str, feature_tag: &str, pts: &[[f64; 2]]) -> Result<(), String> {
    let n = pts.len();
    if n < 3 {
        return Err(format!(
            "{stage}('{feature_tag}'): a profile needs at least 3 vertices, got {n}; a 0/1/2-point \
             profile has no area"
        ));
    }
    for (i, p) in pts.iter().enumerate() {
        if !p[0].is_finite() || !p[1].is_finite() {
            return Err(format!(
                "{stage}('{feature_tag}'): profile vertex {i} is not finite: [{}, {}]",
                p[0], p[1]
            ));
        }
    }
    // Zero-length edges (duplicate consecutive vertices) — a degenerate edge.
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (pts[i], pts[j]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        if dx * dx + dy * dy <= 1e-18 {
            return Err(format!(
                "{stage}('{feature_tag}'): degenerate edge {i} (vertex {i} -> vertex {j}) has zero \
                 length at [{:.6}, {:.6}]; consecutive profile vertices must be distinct",
                a[0], a[1]
            ));
        }
    }
    // Coincident non-adjacent vertices (pinched profile): the loop revisits a point.
    for i in 0..n {
        for j in (i + 1)..n {
            let adjacent = j == i + 1 || (i == 0 && j + 1 == n);
            if adjacent {
                continue;
            }
            let (a, b) = (pts[i], pts[j]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            if dx * dx + dy * dy <= 1e-18 {
                return Err(format!(
                    "{stage}('{feature_tag}'): coincident vertices {i} and {j} at [{:.6}, {:.6}]; a \
                     pinched profile is not a valid closed loop",
                    a[0], a[1]
                ));
            }
        }
    }
    // Self-intersection: reported before the area test so a bow-tie profile names its crossing
    // edges instead of only saying "zero area" (a bow-tie's two lobes cancel exactly).
    for i in 0..n {
        let i2 = (i + 1) % n;
        for j in (i + 1)..n {
            let adjacent = j == i + 1 || (i == 0 && j + 1 == n);
            if adjacent {
                continue;
            }
            let j2 = (j + 1) % n;
            if let Some(hit) = profile_segments_intersection(pts[i], pts[i2], pts[j], pts[j2]) {
                return Err(format!(
                    "{stage}('{feature_tag}'): self-intersecting profile: edge {i} (vertex {i} -> \
                     vertex {i2}) crosses edge {j} (vertex {j} -> vertex {j2}) at [{:.6}, {:.6}]",
                    hit[0], hit[1]
                ));
            }
        }
    }
    // Zero enclosed area (all vertices collinear or the orientation cancels).
    let mut twice_area = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        twice_area += pts[i][0] * pts[j][1] - pts[j][0] * pts[i][1];
    }
    if (twice_area * 0.5).abs() <= 1e-9 {
        return Err(format!(
            "{stage}('{feature_tag}'): the profile encloses zero area; a collinear/degenerate \
             profile cannot become a solid"
        ));
    }
    Ok(())
}

/// Validate the axis of a surface primitive of revolution (contract v3.5.1 D18.1 erratum).
///
/// The trait documentation, the contract appendix and both backends agree that a zero-length axis
/// is an **explicit `Err`** — silently substituting `+Z` made the placement depend on an
/// undocumented convention and was exactly the kind of two-backend divergence the review flagged.
fn validate_primitive_axis(op: &str, axis: [f64; 3]) -> Result<(), String> {
    if !axis.iter().all(|c| c.is_finite()) {
        return Err(invalid_argument(format!("{op}: axis must be finite, got {axis:?}")));
    }
    let norm_sq = axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2];
    if norm_sq <= 1e-24 {
        return Err(invalid_argument(format!(
            "{op}: axis {axis:?} is zero-length; a solid of revolution needs a non-zero axis              direction and this kernel does not substitute a default (contract v3.5.1 D18.1)"
        )));
    }
    Ok(())
}

/// Validate a freshly-built solid before it gets a handle: it must enclose a positive, finite
/// volume and carry at least one triangulable face.
fn validate_constructed_solid(stage: &str, feature_tag: &str, solid: &BRepSolid) -> Result<(), String> {
    let triangles: usize = solid.faces.iter().map(|f| f.triangles.len()).sum();
    if solid.faces.is_empty() || solid.vertices.is_empty() || triangles == 0 {
        return Err(format!(
            "{stage}('{feature_tag}'): construction produced an empty solid (vertices={}, \
             faces={}, triangles={}); refusing to return an empty body as a successful build",
            solid.vertices.len(),
            solid.faces.len(),
            triangles
        ));
    }
    // The threshold is shared with the STEP export precondition (`crate::step_io`), so a solid can
    // never pass construction/boolean here and then be refused as "too small" by the writer.
    if !solid.volume_mm3.is_finite() || solid.volume_mm3 <= crate::step_io::min_solid_volume_mm3() {
        return Err(format!(
            "{stage}('{feature_tag}'): construction produced a non-positive enclosed volume \
             (volume_mm3={:.6e}, faces={}); a body with no enclosed material is not a solid \
             (minimum body volume: {:.1e} mm^3, overridable with AETHER_MIN_SOLID_VOLUME_MM3)",
            solid.volume_mm3,
            solid.faces.len(),
            crate::step_io::min_solid_volume_mm3()
        ));
    }
    Ok(())
}

/// Validate a boolean result: an empty set, a zero-gap contact, a consumed base and a zero/negative
/// volume are refusals, not successful bodies.
fn validate_boolean_result(
    op: ConstructiveOpKind,
    feature_tag: &str,
    solid: &BRepSolid,
    base_volume_mm3: f64,
    tool_volume_mm3: f64,
) -> Result<(), String> {
    let op_name = match op {
        ConstructiveOpKind::BooleanSubtract => "boolean_subtract",
        ConstructiveOpKind::BooleanUnion => "boolean_union",
        ConstructiveOpKind::BooleanIntersect => "boolean_intersect",
        _ => return Ok(()), // only the three CSG booleans are validated here
    };
    let triangles: usize = solid.faces.iter().map(|f| f.triangles.len()).sum();
    if solid.faces.is_empty() || solid.vertices.is_empty() || triangles == 0 {
        let why = match op {
            ConstructiveOpKind::BooleanIntersect => {
                "the operands do not overlap as bodies (disjoint, or touching with a zero-gap \
                 contact so the intersection encloses no volume); an empty intersection is not a body"
            }
            ConstructiveOpKind::BooleanSubtract => {
                "the tool removed the entire base solid, leaving no body; refusing to report an \
                 empty result as a successful cut"
            }
            _ => "both operands were empty, so the union encloses no volume",
        };
        return Err(format!(
            "{op_name}('{feature_tag}') produced an empty solid: {why} (base volume {base_volume_mm3:.6} \
             mm^3, tool volume {tool_volume_mm3:.6} mm^3)"
        ));
    }
    if !solid.volume_mm3.is_finite() {
        return Err(format!(
            "{op_name}('{feature_tag}') produced a non-finite volume ({} mm^3); the boolean result is \
             corrupt",
            solid.volume_mm3
        ));
    }
    // The threshold is shared with the STEP export precondition (`crate::step_io`).
    if solid.volume_mm3.abs() <= crate::step_io::min_solid_volume_mm3() {
        return Err(format!(
            "{op_name}('{feature_tag}') produced a zero-volume solid (volume_mm3={:.6e}, faces={}): \
             the operands only touch (zero gap) or the tool consumed the base; an empty result is \
             not a body",
            solid.volume_mm3,
            solid.faces.len()
        ));
    }
    if solid.volume_mm3 < 0.0 {
        return Err(format!(
            "{op_name}('{feature_tag}') produced a negative-volume solid (volume_mm3={}); the result \
             orientation/topology is invalid and cannot be reported as a body",
            solid.volume_mm3
        ));
    }
    Ok(())
}

/// Pure-Rust Dual-Domain Exact B-Rep + BSP + SDF Hybrid Geometry Kernel implementing `GeometryKernelTrait`.
#[derive(Default)]
pub struct HybridGeometryKernel {
    next_handle: RwLock<u64>,
    solids: RwLock<HashMap<u64, Arc<StoredSolidState>>>,
    /// D17 (表示诚实): the representation-honesty record of the features that can degrade a result.
    ///
    /// The contract's snapshot structure deliberately does not carry the field yet (D17 freezes the
    /// integration point but does not add it in `aether-contracts`), so the kernel exposes it through
    /// [`HybridGeometryKernel::representation_honesty`] instead of silently dropping it.
    representation_honesty: RwLock<HashMap<u64, RepresentationHonesty>>,
    /// Workspace material density in kg/m³ (WP-D1 / M07). `None` = no material explicitly
    /// assigned: snapshots then use the documented default material (structural steel,
    /// 7850 kg/m³) and label it `density_source=assumed_default`.
    mass_density_kg_m3: RwLock<Option<f64>>,
    /// A07: chord (sagitta) tolerance the delivered tessellation must honour. Defaults to
    /// [`FacetTolerance::default`] (0.05 mm); a caller can tighten it to make the delivered
    /// mesh's divergence-integral volume agree with the analytic B-Rep volume (register A06).
    facet_tolerance: RwLock<FacetTolerance>,
    /// A07: what the last delivered tessellation of each handle actually achieved. The snapshot
    /// contract has no field for it (a contract change is a separate work package), so the kernel
    /// exposes it through [`HybridGeometryKernel::facet_tolerance_report`] instead of dropping it.
    facet_tolerance_reports: RwLock<HashMap<u64, FacetToleranceReport>>,
    /// WP-K9 / R24: the per-entity tolerance model of every live handle (contract v3.7 D20.1).
    ///
    /// Bodies get the model of their own geometry ([`crate::tolerance::ToleranceModel::for_solid`]);
    /// a boolean stores the propagated model (`max` of both operands + one round-off step), a rigid
    /// transform keeps the operand's model and a scale multiplies it by the factor. Exposed through
    /// [`HybridGeometryKernel::tolerance_model`] and carried into the step snapshot.
    tolerances: RwLock<HashMap<u64, crate::tolerance::ToleranceModel>>,
}

impl HybridGeometryKernel {
    pub fn new() -> Self {
        Self {
            next_handle: RwLock::new(1),
            solids: RwLock::new(HashMap::new()),
            representation_honesty: RwLock::new(HashMap::new()),
            mass_density_kg_m3: RwLock::new(None),
            facet_tolerance: RwLock::new(FacetTolerance::default()),
            facet_tolerance_reports: RwLock::new(HashMap::new()),
            tolerances: RwLock::new(HashMap::new()),
        }
    }

    /// A07: the chord (sagitta) tolerance currently requested for delivered tessellations.
    pub fn facet_tolerance(&self) -> FacetTolerance {
        *self.facet_tolerance.read().unwrap()
    }

    /// A07: make the chord tolerance configurable. Returns the previous value on success.
    ///
    /// The tolerance must be finite and strictly positive; the default is the documented
    /// [`FacetTolerance::default`] (0.05 mm). Tightening it makes the delivered mesh's
    /// divergence-integral volume converge onto the analytic B-Rep volume (register A06), at the
    /// cost of more triangles.
    pub fn set_facet_tolerance(&self, tolerance: FacetTolerance) -> Result<FacetTolerance, String> {
        if !tolerance.chord_tol_mm.is_finite() || tolerance.chord_tol_mm <= 0.0 {
            return Err(format!(
                "facet chord tolerance must be finite and > 0 mm, got {}",
                tolerance.chord_tol_mm
            ));
        }
        Ok(std::mem::replace(
            &mut *self.facet_tolerance.write().unwrap(),
            tolerance,
        ))
    }

    /// WP-S8 review B2: number of boundary (one-owner) edges of a **delivered** triangle mesh.
    ///
    /// Vertices are welded on a 1e-6 mm grid first: the tessellator emits one vertex per face
    /// boundary (shared positions are welded when the faces agree), so an index-level count would
    /// report every face seam as "boundary". A positive result means the delivered triangles do
    /// not close, i.e. the mesh the product ships (snapshot/STL) is open even when the solid's
    /// B-Rep claims a closed body — the honesty channel must say so instead of shipping a silent
    /// crack (B-spline/loft faces currently tessellate their boundary with a bbox grid that does
    /// not reproduce the adjacent face's sampled loop).
    fn delivered_mesh_boundary_edge_count(mesh: &TessellatedSolidContract) -> usize {
        use std::collections::HashMap;
        let key = |i: usize| -> (i64, i64, i64) {
            let x = mesh.positions.get(3 * i).copied().unwrap_or(f32::NAN);
            let y = mesh.positions.get(3 * i + 1).copied().unwrap_or(f32::NAN);
            let z = mesh.positions.get(3 * i + 2).copied().unwrap_or(f32::NAN);
            (
                (x * 1e6).round() as i64,
                (y * 1e6).round() as i64,
                (z * 1e6).round() as i64,
            )
        };
        let mut edges: HashMap<((i64, i64, i64), (i64, i64, i64)), usize> = HashMap::new();
        for tri in mesh.indices.as_chunks::<3>().0 {
            let k = [key(tri[0] as usize), key(tri[1] as usize), key(tri[2] as usize)];
            for j in 0..3 {
                let (u, v) = (k[j], k[(j + 1) % 3]);
                if u == v {
                    continue;
                }
                let edge = if u < v { (u, v) } else { (v, u) };
                *edges.entry(edge).or_insert(0) += 1;
            }
        }
        edges.values().filter(|&&count| count == 1).count()
    }

    /// WP-K11 follow-up (WP-S8 review B1): true when `solid`'s **stored** triangles are the very
    /// mesh the report describes.
    ///
    /// `facet_tolerance_reports` is written by two different producers:
    /// * [`Self::tessellate_exact_result_with_report`] (boolean results) — there the stored
    ///   `BRepSolid` **is** the chord-refined delivery mesh, so reusing it is a pure win;
    /// * `export_snapshot` / `solid_mesh` — these only *measure* a delivery pass; the stored
    ///   `BRepSolid` may still be the historical internal mesh. A loft is the canonical example:
    ///   its feature attaches an exact B-Rep but keeps a 20-triangle skin as the stored mesh while
    ///   the delivery tessellation has 604 triangles. Reusing the stored mesh there is what made
    ///   `/api/export/stl` ship 20 triangles (128,640 mm³) next to a 604-triangle snapshot
    ///   (116,662 mm³) — a +10.38 % mismatch between two channels of the same product.
    ///
    /// The check is independent of *who* wrote the report: it requires the stored triangle count
    /// to equal the report's, and the stored mesh's divergence-integral volume to equal the
    /// report's measured `tessellated_volume_mm3`. Both are properties of the mesh the report was
    /// computed from, so a stale/other mesh can never pass. Cost is O(triangles) — far below the
    /// tessellation it guards.
    fn stored_mesh_matches_delivery_report(solid: &BRepSolid, report: &FacetToleranceReport) -> bool {
        let mut triangle_count = 0usize;
        let mut flat_tris: Vec<[usize; 3]> = Vec::new();
        for face in &solid.faces {
            triangle_count += face.triangles.len();
            flat_tris.extend(face.triangles.iter().copied());
        }
        if triangle_count != report.triangle_count || flat_tris.is_empty() {
            return false;
        }
        let mesh_volume = crate::exact_tessellator::mesh_divergence_volume(&solid.vertices, &flat_tris);
        let scale = report.tessellated_volume_mm3.abs().max(1.0);
        (mesh_volume - report.tessellated_volume_mm3).abs() <= 1e-9 * scale
    }

    /// A07: the chord-tolerance report of the last mesh delivered for `handle`, when its solid
    /// carries an exact B-Rep (a mesh-only solid cannot state a chord bound).
    pub fn facet_tolerance_report(&self, handle: u64) -> Option<FacetToleranceReport> {
        self.facet_tolerance_reports.read().unwrap().get(&handle).cloned()
    }

    /// WP-K11 (M20): N-ary subtract — remove every tool from `base` with **one** exact boolean
    /// fold and **one** final tessellation.
    ///
    /// This is an inherent method, deliberately not a new `GeometryKernelTrait` member (the
    /// contract is frozen; a bulk-boolean trait addition would be a contract change). Callers that
    /// hold the concrete kernel can use it; everybody else keeps the trait's one-boolean-per-tool
    /// behaviour. The evaluator reaches it through [`aether_contracts`]-typed downcasting in
    /// `aether_lang::evaluator::BatchKernel`, exactly like WP-I1's persistent-id accessors.
    ///
    /// Semantics are identical to `N` consecutive `boolean_op(.., BooleanSubtract)` calls:
    /// * the exact fast path folds the tools into the retained exact B-Rep (each intermediate is
    ///   audited with `validate_closed_manifold`, so a partially folded B-Rep is never returned);
    /// * any tool that the exact path cannot fold (or that produces a non-manifold intermediate)
    ///   falls back to the historical sequential loop — never to an approximating substitute.
    pub fn boolean_subtract_many(
        &self,
        base_handle: u64,
        tool_handles: &[u64],
        feature_tag: &str,
    ) -> Result<u64, String> {
        if tool_handles.is_empty() {
            return Ok(base_handle);
        }
        let t0 = Instant::now();
        let base_st = self.get_solid(base_handle)?;

        // -- fast path: fold every tool into the retained exact B-Rep, tessellate once ---------
        let mut folded = base_st.solid.exact_brep.clone();
        let mut foldable = folded.is_some();
        // The sequential path keeps the *last* boolean's ghost tool body on the final handle
        // (`export_snapshot` ships it as `ghost_tool_mesh`). The batch must not silently drop it,
        // so the ghost of the last fold travels with the batched result.
        let mut last_ghost = None;
        if let Some(exact) = folded.as_mut() {
            for &tool_handle in tool_handles {
                let Ok(tool_st) = self.get_solid(tool_handle) else {
                    foldable = false;
                    break;
                };
                let Some(tool_exact) = tool_st.solid.exact_brep.as_ref() else {
                    foldable = false;
                    break;
                };
                match boolean_exact_brep(exact, tool_exact, ConstructiveOpKind::BooleanSubtract, feature_tag) {
                    Ok((result, ghost)) if result.validate_closed_manifold().is_ok() => {
                        last_ghost = ghost;
                        *exact = result;
                    }
                    _ => {
                        foldable = false;
                        break;
                    }
                }
            }
        }
        if foldable {
            let exact = folded.expect("checked above");
            let (solid, report) = self.tessellate_exact_result_with_report(&exact);
            if solid.is_watertight && solid.volume_mm3 > 1e-6 {
                let ghost = last_ghost.map(|ghost| tessellate_exact_brep_to_solid(&ghost));
                let handle = self.alloc_solid(StoredSolidState {
                    solid,
                    ghost,
                    volume_before_mm3: base_st.solid.volume_mm3,
                    execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
                    warning: None,
                });
                if let Some(report) = report {
                    self.store_facet_tolerance_report(handle, report);
                }
                return Ok(handle);
            }
        }

        // -- fallback: the historical sequence, one boolean per tool -------------------------
        let mut handle = base_handle;
        for &tool_handle in tool_handles {
            handle = GeometryKernelTrait::boolean_op(
                self,
                handle,
                tool_handle,
                ConstructiveOpKind::BooleanSubtract,
                feature_tag,
            )?;
        }
        Ok(handle)
    }

    /// Guard for [`HybridGeometryKernel::tessellate_exact_result_with_report`]: true when the
    /// historical 40-segment internal triangulation already equals the delivery tessellation at
    /// `tolerance` (every face is `Plane` or a full 2*pi `Cylindrical` sleeve whose radius keeps
    /// 40-segment chord sagitta within `tolerance`, and all curves are lines or full circles within
    /// the same bound). Only then can the boolean handle cache the delivery triangles directly
    /// without altering internal `BRepSolid` face bounds / BSP operands (`WP-S8` vs `WP-K11`).
    fn exact_internal_matches_delivery_tolerance(exact: &ExactManifoldSolidBRep, tolerance: FacetTolerance) -> bool {
        const HISTORICAL_FIXED_SEGMENTS: f64 = 40.0;
        let tol = tolerance.chord_tol_mm;
        if !tol.is_finite() || tol <= 0.0 {
            return false;
        }
        let max_sagitta_factor = 1.0 - (std::f64::consts::PI / HISTORICAL_FIXED_SEGMENTS).cos();
        let radius_fits_40 =
            |radius: f64| -> bool { radius.is_finite() && radius.abs() * max_sagitta_factor <= tol * 0.999 };

        for edge in exact.edges.values() {
            match &edge.curve_3d {
                ExactCurve3D::Line { .. } => {}
                ExactCurve3D::Circle { radius, .. } => {
                    let sweep = (edge.t_end - edge.t_start).abs();
                    if sweep < std::f64::consts::TAU - 1e-4 || !radius_fits_40(*radius) {
                        return false;
                    }
                }
                ExactCurve3D::Ellipse { .. } | ExactCurve3D::BSplineWithKnots { .. } => {
                    return false;
                }
            }
        }

        for face in exact.faces.values() {
            match &face.surface {
                ExactSurface3D::Plane { .. } => {}
                ExactSurface3D::Cylindrical { radius, .. } => {
                    let is_full_sleeve = face.bounds.len() == 1
                        && face.bounds[0].coedges.len() == 4
                        && face.bounds[0].coedges[1].edge_id == face.bounds[0].coedges[3].edge_id
                        && radius_fits_40(*radius);
                    if !is_full_sleeve {
                        return false;
                    }
                }
                ExactSurface3D::Conical { .. }
                | ExactSurface3D::Spherical { .. }
                | ExactSurface3D::Toroidal { .. }
                | ExactSurface3D::BSplineSurfaceWithKnots { .. } => return false,
            }
        }
        true
    }

    /// WP-K11 (M20): tessellate an exact boolean result **once**, at the delivery chord tolerance,
    /// when the internal 40-segment discretization already coincides with the delivery tolerance
    /// (so e.g. drilled bolt-hole chains keep single-tessellation speed without changing the
    /// internal `BRepSolid` bounds/meshes on large-radius cylinders or free-form faces).
    ///
    /// Otherwise keeps the historical internal triangulation (`tessellate_exact_brep_to_solid`) and
    /// leaves `facet_report = None` so [`Self::delivery_tessellation`] performs the chord-refined
    /// delivery pass on demand (per WP-S8).
    fn tessellate_exact_result_with_report(
        &self,
        exact: &ExactManifoldSolidBRep,
    ) -> (BRepSolid, Option<FacetToleranceReport>) {
        let tolerance = self.facet_tolerance();
        if !Self::exact_internal_matches_delivery_tolerance(exact, tolerance) {
            return (tessellate_exact_brep_to_solid(exact), None);
        }
        let (refined, report) = tessellate_exact_brep_with_facet_tolerance(exact, tolerance);
        let (b_cnt, nm_cnt, mo_cnt) = crate::brep::validate_triangle_mesh_manifold(&refined.faces);
        if refined.is_watertight && b_cnt == 0 && nm_cnt == 0 && mo_cnt == 0 && refined.volume_mm3 > 1e-6 {
            (refined, Some(report))
        } else {
            (tessellate_exact_brep_to_solid(exact), None)
        }
    }

    // ========================================================================
    // WP-I1 (register M08, R55): TNP — persistent topology ids and selector rebinding.
    //
    // These are *inherent* methods, deliberately not new `GeometryKernelTrait` members: the
    // contract is untouched (no D-0xx authorisation was granted for a trait change). The `u64`
    // handle semantics and the `u32` face/edge ordinals are unchanged; the persistent ids live
    // beside them, so every existing consumer of `query_selector` / `face_metadata` keeps working.
    // ========================================================================

    /// Persistent-id map of the solid behind `handle` (faces + edges).
    ///
    /// The ids are derived from a coarse parameter-invariant signature (surface type, outward
    /// direction, adjacency topology, inner-cavity flag) plus a stable tie rank inside a collision
    /// group — see [`crate::persistent_id`]. They survive a dimension change, unlike `face_id` /
    /// `edge_id`.
    pub fn persistent_ids(&self, handle: u64) -> Result<crate::persistent_id::SolidPersistentIds, String> {
        let st = self.get_solid(handle)?;
        Ok(crate::persistent_id::SolidPersistentIds::build(&st.solid))
    }

    /// Freeze a `faces(...)` / `edges(...)` selector result onto persistent ids.
    pub fn bind_selector(
        &self,
        handle: u64,
        selector: &SemanticSelectorContract,
    ) -> Result<crate::persistent_id::BoundSelection, String> {
        let st = self.get_solid(handle)?;
        crate::persistent_id::BoundSelection::bind(&st.solid, selector)
    }

    /// Re-resolve a frozen selection on the solid behind `handle` (e.g. after a parameter change
    /// rebuilt it). `Err` when any selected entity did not survive — never a partial rebind.
    pub fn rebind_selection(
        &self,
        handle: u64,
        selection: &crate::persistent_id::BoundSelection,
    ) -> Result<Vec<u32>, String> {
        let st = self.get_solid(handle)?;
        selection.rebind(&st.solid)
    }

    /// Persistent-id rematch report between the solid behind `old_handle` and the rebuilt solid
    /// behind `rebuilt_handle`.
    pub fn rematch_persistent_ids(
        &self,
        old_handle: u64,
        rebuilt_handle: u64,
    ) -> Result<crate::persistent_id::RematchReport, String> {
        let old = self.get_solid(old_handle)?;
        let rebuilt = self.get_solid(rebuilt_handle)?;
        Ok(crate::persistent_id::rematch(&old.solid, &rebuilt.solid))
    }

    fn store_facet_tolerance_report(&self, handle: u64, report: FacetToleranceReport) {
        self.facet_tolerance_reports.write().unwrap().insert(handle, report);
    }

    /// A07/A06: the mesh handed to delivery consumers (snapshots, STL/3MF export, assembly).
    ///
    /// For a solid with an exact B-Rep this is the *tolerance-driven* tessellation of that B-Rep
    /// (and its measured report), never the historical internal mesh: the delivered triangles are
    /// then a representation of the analytic solid whose chord deviation is known. A mesh-only
    /// solid keeps its own triangles and reports no chord bound.
    ///
    /// WP-K11 (M20): when the handle already carries a delivery tessellation *at the tolerance the
    /// caller is asking for* — which is what [`HybridGeometryKernel::boolean_op`] just produced for
    /// its result — the same triangles are converted and returned instead of re-triangulating the
    /// exact B-Rep a second time. A 29-step chain used to triangulate every intermediate solid
    /// twice (once for the handle, once for its snapshot); on a plate whose face carries one inner
    /// loop per hole that second pass dominated the rebuild.
    fn delivery_tessellation(
        &self,
        handle: u64,
        solid: &crate::brep::BRepSolid,
    ) -> (TessellatedSolidContract, Option<FacetToleranceReport>) {
        let requested = self.facet_tolerance();
        if solid.exact_brep.is_some() {
            if let Some(report) = self.facet_tolerance_report(handle) {
                if (report.requested_chord_tol_mm - requested.chord_tol_mm).abs() <= 1e-15
                    && Self::stored_mesh_matches_delivery_report(solid, &report)
                {
                    return (crate::brep::tessellate_brep_solid(solid), Some(report));
                }
            }
        }
        match solid.exact_brep.as_ref() {
            Some(exact) => {
                let (tessellated, report) = tessellate_exact_brep_with_facet_tolerance(exact, requested);
                (crate::brep::tessellate_brep_solid(&tessellated), Some(report))
            }
            None => (crate::brep::tessellate_brep_solid(solid), None),
        }
    }

    /// D17: the representation-honesty record produced together with `handle`, when the operation that
    /// produced it has one to report. `None` means "this feature does not degrade the representation".
    pub fn representation_honesty(&self, handle: u64) -> Option<RepresentationHonesty> {
        self.representation_honesty.read().unwrap().get(&handle).cloned()
    }

    fn store_representation_honesty(&self, handle: u64, honesty: RepresentationHonesty) {
        self.representation_honesty.write().unwrap().insert(handle, honesty);
    }

    /// D17: export `handle` to STEP and return the representation honesty of *that export*.
    ///
    /// The trait's `write_step` can only return bytes (it has no channel for the five fields), so the
    /// honest variant lives here: a `FACETED_BREP` fallback is reported as `degraded: true` with the
    /// reason instead of looking like a normal export (register S06/A07).
    pub fn write_step_with_honesty(&self, handle: u64) -> Result<(Vec<u8>, RepresentationHonesty), String> {
        let st = self.get_solid(handle)?;
        // S02/S15: the D17 channel refuses a non-body too, with the explicit reason.
        crate::step_io::validate_step_exportable_solid(&st.solid)?;
        let mut writer = StepPart21Writer::new(true);
        let export = writer.compile_brep_solid_to_stp_with_honesty(&st.solid);
        Ok((export.text.into_bytes(), export.honesty))
    }

    pub fn alloc_solid(&self, state: StoredSolidState) -> u64 {
        // WP-K9 / R24: every allocated body records the tolerance model of the geometry it carries;
        // operations that change the accuracy (boolean / scale / sew) overwrite it right after.
        let model = crate::tolerance::ToleranceModel::for_solid(&state.solid);
        let mut h_guard = self.next_handle.write().unwrap();
        let h = *h_guard;
        *h_guard += 1;
        drop(h_guard);
        self.solids.write().unwrap().insert(h, Arc::new(state));
        self.tolerances.write().unwrap().insert(h, model);
        h
    }

    /// WP-K9 / R24 (contract v3.7 D20.1): the per-entity tolerance model of `handle`, if the handle
    /// exists. `None` means "no such handle", never "tolerance 0".
    pub fn tolerance_model(&self, handle: u64) -> Option<crate::tolerance::ToleranceModel> {
        self.tolerances.read().unwrap().get(&handle).cloned()
    }

    /// WP-K9 / R24: overwrite the tolerance model of an existing handle (used by the operations
    /// whose result model is not simply the model of the resulting geometry: boolean / transform /
    /// sew). Returns `false` when the handle does not exist.
    pub fn set_tolerance_model(&self, handle: u64, model: crate::tolerance::ToleranceModel) -> bool {
        let mut guard = self.tolerances.write().unwrap();
        match guard.get_mut(&handle) {
            Some(slot) => {
                *slot = model;
                true
            }
            None => false,
        }
    }

    /// WP-K9 / R24: sew `handle` at `target_tolerance_mm`, returning the new handle and the
    /// kernel-level report (contract v3.7 D20.3). The exact B-Rep is dropped from the sewn body:
    /// welding moves vertices, so keeping the pre-weld exact record would be a lie.
    ///
    /// This is the inherent, full-report form; the trait method [`crate::tolerance`]'s
    /// `sew_solid` returns the same operation projected into the frozen contract report.
    pub fn sew_solid_report(
        &self,
        handle: u64,
        target_tolerance_mm: f64,
    ) -> Result<(u64, crate::tolerance::SewReport), String> {
        let state = self.get_solid(handle)?;
        let (sewn, report, model) = crate::tolerance::sew_solid(&state.solid, target_tolerance_mm)?;
        let new_handle = self.alloc_solid(StoredSolidState {
            solid: sewn,
            ghost: None,
            volume_before_mm3: state.solid.volume_mm3,
            execution_time_ms: 0.0,
            warning: None,
        });
        self.set_tolerance_model(new_handle, model);
        Ok((new_handle, report))
    }

    pub fn get_solid(&self, handle: u64) -> Result<Arc<StoredSolidState>, String> {
        self.solids
            .read()
            .unwrap()
            .get(&handle)
            .cloned()
            .ok_or_else(|| format!("Invalid solid handle {}", handle))
    }

    pub fn revolve_profile(
        &self,
        profile_rz: &[[f64; 2]],
        axis_origin: [f64; 3],
        axis_dir: [f64; 3],
        angle_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        // S15: `angle = 0` used to produce a single-face "solid" (volume 0) and a negative radial
        // coordinate inverted the body. A revolution needs a positive sweep angle and profiles that
        // do not cross the axis into negative radius.
        if !angle_deg.is_finite() || angle_deg <= 0.0 {
            return Err(invalid_argument(format!(
                "revolve('{feature_tag}'): angle must be positive and finite, got {angle_deg}"
            )));
        }
        if angle_deg > 360.0 {
            return Err(invalid_argument(format!(
                "revolve('{feature_tag}'): angle must be <= 360 deg, got {angle_deg}"
            )));
        }
        if profile_rz.len() < 2 {
            return Err(invalid_argument(format!(
                "revolve('{feature_tag}'): a profile needs at least 2 (radius, height) points, got {}",
                profile_rz.len()
            )));
        }
        for (i, p) in profile_rz.iter().enumerate() {
            if !p[0].is_finite() || !p[1].is_finite() {
                return Err(invalid_argument(format!(
                    "revolve('{feature_tag}'): profile point {i} is not finite: [{}, {}]",
                    p[0], p[1]
                )));
            }
            if p[0] < 0.0 {
                return Err(invalid_argument(format!(
                    "revolve('{feature_tag}'): profile point {i} has negative radius {} at height {}; \
                     a profile crossing the axis is not a valid solid of revolution",
                    p[0], p[1]
                )));
            }
        }
        let t0 = Instant::now();
        let solid = revolve_profile_brep(profile_rz, axis_origin, axis_dir, angle_deg, feature_tag)?;
        validate_constructed_solid("revolve", feature_tag, &solid)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    pub fn sweep_profile(
        &self,
        profile_2d: &[[f64; 2]],
        path_3d: &[[f64; 3]],
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let solid = sweep_profile_brep(profile_2d, path_3d, feature_tag)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    pub fn loft_sections(&self, sections: &[Vec<[f64; 3]>], feature_tag: &str) -> Result<u64, String> {
        let t0 = Instant::now();
        let solid = loft_sections_brep(sections, feature_tag)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    pub fn mirror_solid(
        &self,
        base_handle: u64,
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        merge_union: bool,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base = self.get_solid(base_handle)?;
        let mirrored = mirror_brep_solid(&base.solid, plane_origin, plane_normal, feature_tag);
        let solid = if merge_union {
            let (u, _) = boolean_brep(&base.solid, &mirrored, ConstructiveOpKind::BooleanUnion, feature_tag)?;
            u
        } else {
            mirrored
        };
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: base.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    pub fn translate_solid(&self, base_handle: u64, delta: [f64; 3], feature_tag: &str) -> Result<u64, String> {
        // WP-K6 (D-017 Q4 / action 4): a non-finite delta would propagate NaN into every vertex
        // and still report success. Refuse it before the B-Rep is touched, matching the OCCT
        // backend's `translate_solid` guard.
        if !delta.iter().all(|c| c.is_finite()) {
            return Err(format!(
                "translate_solid: delta must be finite, got {delta:?}; a NaN/infinite translation \
                 would produce NaN geometry while reporting success"
            ));
        }
        let t0 = Instant::now();
        let base = self.get_solid(base_handle)?;
        let moved = translate_brep_solid(&base.solid, delta, feature_tag);
        let moved_model = self
            .tolerance_model(base_handle)
            .unwrap_or_else(|| crate::tolerance::ToleranceModel::for_solid(&base.solid))
            .after_isometry();
        let handle = self.alloc_solid(StoredSolidState {
            solid: moved,
            ghost: None,
            volume_before_mm3: base.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        });
        self.set_tolerance_model(handle, moved_model);
        Ok(handle)
    }

    /// Rotate about `axis` through the world origin by `angle_deg` degrees (contract v3.2, D11 #21).
    ///
    /// The rotation is a proper isometry: volume is preserved and the analytical B-Rep survives.
    pub fn rotate_solid(
        &self,
        base_handle: u64,
        axis: [f64; 3],
        angle_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base = self.get_solid(base_handle)?;
        let rotated = rotate_brep_solid(&base.solid, axis, angle_deg, feature_tag)?;
        let rotated_model = self
            .tolerance_model(base_handle)
            .unwrap_or_else(|| crate::tolerance::ToleranceModel::for_solid(&base.solid))
            .after_isometry();
        let handle = self.alloc_solid(StoredSolidState {
            solid: rotated,
            ghost: None,
            volume_before_mm3: base.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        });
        self.set_tolerance_model(handle, rotated_model);
        Ok(handle)
    }

    /// Uniformly scale about the world origin by `factor` (contract v3.2, D11 #22).
    pub fn scale_solid(&self, base_handle: u64, factor: f64, feature_tag: &str) -> Result<u64, String> {
        let t0 = Instant::now();
        let base = self.get_solid(base_handle)?;
        let base_model = self
            .tolerance_model(base_handle)
            .unwrap_or_else(|| crate::tolerance::ToleranceModel::for_solid(&base.solid));
        let scaled = scale_brep_solid(&base.solid, factor, feature_tag)?;
        let scaled_model = base_model
            .after_scale(factor)
            .map_err(|reason| format!("scale_solid('{feature_tag}'): {reason}"))?;
        let handle = self.alloc_solid(StoredSolidState {
            solid: scaled,
            ghost: None,
            volume_before_mm3: base.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        });
        self.set_tolerance_model(handle, scaled_model);
        Ok(handle)
    }
}

/// Stamps the analytic face channel with TNP names (WP-18.3).
///
/// The name is computed by the shared rule of [`aether_contracts::persistent_ids`] — the same one
/// the OCCT channel uses — from the metadata the backend publishes, so
/// `GeometryKernelTrait::persistent_ids` answers identically for both backends even though they
/// build geometry in completely different ways. The richer WP-I1 audit map
/// ([`crate::persistent_id::SolidPersistentIds`], reachable through
/// [`HybridGeometryKernel::persistent_ids`] and [`HybridGeometryKernel::rebind_selection`]) keeps
/// its own namespace: it is a per-solid signature map with evidence rows, not the contract field.
fn stamp_face_persistent_ids(solid: &BRepSolid, faces: &mut [FaceMetadataContract]) -> Result<(), String> {
    aether_contracts::persistent_ids::assign_face_persistent_ids(faces, (solid.bbox_min, solid.bbox_max))
        .map_err(|error| format!("face_metadata: TNP names: {error}"))
}

/// Stamps the analytic edge channel with TNP names (WP-18.3); see [`stamp_face_persistent_ids`].
fn stamp_edge_persistent_ids(solid: &BRepSolid, edges: &mut [EdgeMetadataContract]) -> Result<(), String> {
    aether_contracts::persistent_ids::assign_edge_persistent_ids(edges, (solid.bbox_min, solid.bbox_max))
        .map_err(|error| format!("edge_metadata: TNP names: {error}"))
}

impl GeometryKernelTrait for HybridGeometryKernel {
    fn create_box(&self, dx: f64, dy: f64, dz: f64, feature_tag: &str) -> Result<u64, String> {
        // S15: a non-positive extent would build a degenerate or negative-volume solid.
        // `make_box_brep` is infallible, so the guard belongs here, on the public trait
        // entry point that every direct kernel caller goes through.
        if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() || dx <= 0.0 || dy <= 0.0 || dz <= 0.0 {
            return Err(invalid_argument(format!(
                "create_box: extents must be finite and positive, got ({dx}, {dy}, {dz}); \
                 a non-positive extent would build a degenerate or negative-volume solid"
            )));
        }
        let t0 = Instant::now();
        let solid = make_box_brep(dx, dy, dz, feature_tag);
        validate_constructed_solid("box", feature_tag, &solid)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn create_cylinder(
        &self,
        radius: f64,
        height: f64,
        center: [f64; 3],
        axis: [f64; 3],
        feature_tag: &str,
    ) -> Result<u64, String> {
        // S15: a non-positive radius/height would build a degenerate or negative-volume solid.
        // The OCCT backend documents a signed height there (negative = shaft points the other way),
        // but the analytic backend has no such direction convention: `make_cylinder_brep` with a
        // negative height produced a watertight solid whose signed volume is negative (silent
        // wrong part). It is therefore refused here, consistently with `create_box`. DSL callers
        // are additionally guarded by the evaluator's `positive_dimension` check.
        if !radius.is_finite() || radius <= 0.0 {
            return Err(invalid_argument(format!(
                "create_cylinder: radius must be a finite positive dimension, got {radius}"
            )));
        }
        if !height.is_finite() || height <= 0.0 {
            return Err(invalid_argument(format!(
                "create_cylinder: height must be a finite positive dimension, got {height}; \
                 the analytic backend has no reverse-direction convention, so a negative height \
                 would build a negative-volume solid"
            )));
        }
        if !center.iter().all(|c| c.is_finite()) || !axis.iter().all(|c| c.is_finite()) {
            return Err(invalid_argument(format!(
                "create_cylinder: centre {center:?} / axis {axis:?} must be finite"
            )));
        }
        let t0 = Instant::now();
        let solid = make_cylinder_brep(radius, height, center, axis, feature_tag);
        validate_constructed_solid("cylinder", feature_tag, &solid)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    // ---- Contract v3.5 (D18): closed analytic surface primitives (WP-K7) ------------------

    fn sphere_solid(&self, radius: f64, center: [f64; 3], feature_tag: &str) -> Result<u64, String> {
        if !radius.is_finite() || radius <= 0.0 {
            return Err(invalid_argument(format!(
                "sphere_solid: radius must be a finite positive dimension, got {radius}; a \
                 non-positive radius would build a degenerate or inverted ball"
            )));
        }
        if !center.iter().all(|c| c.is_finite()) {
            return Err(invalid_argument(format!(
                "sphere_solid: center must be finite, got {center:?}"
            )));
        }
        let t0 = Instant::now();
        let solid = make_sphere_brep(radius, center, feature_tag);
        validate_constructed_solid("sphere", feature_tag, &solid)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn cone_solid(
        &self,
        r1: f64,
        r2: f64,
        height: f64,
        center: [f64; 3],
        axis: [f64; 3],
        feature_tag: &str,
    ) -> Result<u64, String> {
        if !r1.is_finite() || r1 <= 0.0 {
            return Err(invalid_argument(format!(
                "cone_solid: base radius r1 must be a finite positive dimension, got {r1}; a \
                 cone needs a non-degenerate base circle"
            )));
        }
        if !r2.is_finite() || r2 < 0.0 {
            return Err(invalid_argument(format!(
                "cone_solid: top radius r2 must be finite and >= 0 (0 = apex cone), got {r2}"
            )));
        }
        if !height.is_finite() || height <= 0.0 {
            return Err(invalid_argument(format!(
                "cone_solid: height must be a finite positive dimension, got {height}"
            )));
        }
        if !center.iter().all(|c| c.is_finite()) {
            return Err(invalid_argument(format!(
                "cone_solid: center must be finite, got {center:?}"
            )));
        }
        validate_primitive_axis("cone_solid", axis)?;
        let t0 = Instant::now();
        let solid = make_cone_brep(r1, r2, height, center, axis, feature_tag)?;
        validate_constructed_solid("cone", feature_tag, &solid)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn torus_solid(
        &self,
        major_radius: f64,
        minor_radius: f64,
        center: [f64; 3],
        axis: [f64; 3],
        feature_tag: &str,
    ) -> Result<u64, String> {
        if !major_radius.is_finite() || major_radius <= 0.0 {
            return Err(invalid_argument(format!(
                "torus_solid: major radius must be a finite positive dimension, got {major_radius}"
            )));
        }
        if !minor_radius.is_finite() || minor_radius <= 0.0 {
            return Err(invalid_argument(format!(
                "torus_solid: minor radius must be a finite positive dimension, got {minor_radius}"
            )));
        }
        if minor_radius >= major_radius {
            return Err(invalid_argument(format!(
                "torus_solid: the tube must be thinner than the ring (minor_radius < major_radius); \
                 got minor_radius={minor_radius}, major_radius={major_radius} — a self-intersecting \
                 torus is not a valid solid"
            )));
        }
        if !center.iter().all(|c| c.is_finite()) {
            return Err(invalid_argument(format!(
                "torus_solid: center must be finite, got {center:?}"
            )));
        }
        validate_primitive_axis("torus_solid", axis)?;
        let t0 = Instant::now();
        let solid = make_torus_brep(major_radius, minor_radius, center, axis, feature_tag)?;
        validate_constructed_solid("torus", feature_tag, &solid)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn extrude_polygon(
        &self,
        pts_2d: &[[f64; 2]],
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        distance: f64,
        draft_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        // S15: a zero/negative extrusion distance would build an inverted or empty solid.
        if !distance.is_finite() || distance <= 0.0 {
            return Err(invalid_argument(format!(
                "extrude_polygon: distance must be a finite positive dimension, got {distance}"
            )));
        }
        // S15 (WP-S7): a self-intersecting / pinched / zero-length-edge profile used to become a
        // 0-volume "solid" that still exported as MANIFOLD_SOLID_BREP. The profile gate names the
        // degenerate edge / crossing edges and their positions.
        if !draft_deg.is_finite() || draft_deg.abs() >= 89.0 {
            return Err(invalid_argument(format!(
                "extrude('{feature_tag}'): draft must be finite and |draft| < 89 deg, got {draft_deg}"
            )));
        }
        validate_profile_2d("extrude", feature_tag, pts_2d).map_err(invalid_argument)?;
        let t0 = Instant::now();
        let mut solid = extrude_polygon_brep(pts_2d, plane_origin, plane_normal, distance, draft_deg, feature_tag)?;
        validate_constructed_solid("extrude", feature_tag, &solid)?;
        if let Ok(exact) = extrude_polygon_exact(pts_2d, plane_origin, plane_normal, distance, draft_deg, feature_tag) {
            solid.exact_brep = Some(exact);
        }
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn boolean_op(
        &self,
        base_handle: u64,
        tool_handle: u64,
        op: ConstructiveOpKind,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base_st = self.get_solid(base_handle)?;
        let tool_st = self.get_solid(tool_handle)?;

        // Try Exact Dual-Domain B-Rep Boolean first so analytical surfaces & PCurve loops survive!
        let exact_attempt = match (&base_st.solid.exact_brep, &tool_st.solid.exact_brep) {
            (Some(ea), Some(eb)) => boolean_exact_brep(ea, eb, op, feature_tag).ok(),
            _ => None,
        };

        let (solid, ghost, facet_report) = if let Some((exact_res, exact_ghost)) = exact_attempt {
            // WP-K11 (M20): tessellate the exact result once at the delivery chord tolerance and
            // keep the report on the handle, so `delivery_tessellation` can hand the identical
            // triangles to the snapshot instead of triangulating the same exact B-Rep again.
            let (exact_solid, report) = self.tessellate_exact_result_with_report(&exact_res);
            if exact_solid.is_watertight && exact_solid.volume_mm3 > 1e-6 {
                let ghost_solid = exact_ghost.map(|eg| tessellate_exact_brep_to_solid(&eg));
                (exact_solid, ghost_solid, report)
            } else {
                let (solid, ghost) = boolean_brep(&base_st.solid, &tool_st.solid, op, feature_tag)?;
                (solid, ghost, None)
            }
        } else {
            let (solid, ghost) = boolean_brep(&base_st.solid, &tool_st.solid, op, feature_tag)?;
            (solid, ghost, None)
        };

        // S02: an empty boolean result (disjoint operands, a zero-gap/tangent contact, or a tool
        // that consumed the base) used to be returned as a handle, exported as a 1,801 B "legal"
        // FACETED STEP and answered with HTTP 200 — indistinguishable from "no interference".
        // Refuse it here, before the empty body can enter the workspace.
        validate_boolean_result(
            op,
            feature_tag,
            &solid,
            base_st.solid.volume_mm3,
            tool_st.solid.volume_mm3,
        )?;

        let handle = self.alloc_solid(StoredSolidState {
            solid,
            ghost,
            volume_before_mm3: base_st.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        });
        if let Some(report) = facet_report {
            self.store_facet_tolerance_report(handle, report);
        }
        // Contract v3.7 D20.2.1: the result can only be as well placed as its worst operand, plus
        // this operation's own round-off step. Never `min`, never additive over the operands.
        let base_model = self
            .tolerance_model(base_handle)
            .unwrap_or_else(|| crate::tolerance::ToleranceModel::for_solid(&base_st.solid));
        let tool_model = self
            .tolerance_model(tool_handle)
            .unwrap_or_else(|| crate::tolerance::ToleranceModel::for_solid(&tool_st.solid));
        self.set_tolerance_model(
            handle,
            crate::tolerance::ToleranceModel::propagate_boolean(&base_model, &tool_model),
        );
        Ok(handle)
    }

    fn apply_fillet(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        feature_tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        let t0 = Instant::now();
        let base_st = self.get_solid(base_handle)?;
        let (solid, report) = apply_fillet_with_self_healing_report(&base_st.solid, selector, radius_mm, feature_tag)?;
        let h = self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: base_st.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: report.warning.clone(),
        });
        // D17: the fillet result is a faceted approximation of the rolling-ball arc and may carry a
        // reduced radius; that record travels with the handle instead of being dropped.
        self.store_representation_honesty(h, report.honesty.clone());
        Ok((h, report.warning))
    }

    fn apply_chamfer(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base_st = self.get_solid(base_handle)?;
        let solid = apply_chamfer_geometry(&base_st.solid, selector, distance_mm, feature_tag)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: base_st.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn revolve_profile(
        &self,
        profile_rz: &[[f64; 2]],
        axis_origin: [f64; 3],
        axis_dir: [f64; 3],
        angle_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        HybridGeometryKernel::revolve_profile(self, profile_rz, axis_origin, axis_dir, angle_deg, feature_tag)
    }

    fn sweep_profile(&self, profile_2d: &[[f64; 2]], path_3d: &[[f64; 3]], feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::sweep_profile(self, profile_2d, path_3d, feature_tag)
    }

    fn loft_sections(&self, sections: &[Vec<[f64; 3]>], feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::loft_sections(self, sections, feature_tag)
    }

    fn mirror_solid(
        &self,
        base_handle: u64,
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        merge_union: bool,
        feature_tag: &str,
    ) -> Result<u64, String> {
        HybridGeometryKernel::mirror_solid(self, base_handle, plane_origin, plane_normal, merge_union, feature_tag)
    }

    fn translate_solid(&self, base_handle: u64, delta: [f64; 3], feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::translate_solid(self, base_handle, delta, feature_tag)
    }

    fn rotate_solid(&self, base_handle: u64, axis: [f64; 3], angle_deg: f64, feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::rotate_solid(self, base_handle, axis, angle_deg, feature_tag)
    }

    fn scale_solid(&self, base_handle: u64, factor: f64, feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::scale_solid(self, base_handle, factor, feature_tag)
    }

    fn apply_shell(
        &self,
        base_handle: u64,
        open_faces: &SemanticSelectorContract,
        thickness_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base_st = self.get_solid(base_handle)?;
        let mut solid = apply_shell_with_self_healing(&base_st.solid, open_faces, thickness_mm, feature_tag)?;
        // WP-K10 / R09: a **closed** shell (no face removed) keeps the base body's outer boundary and
        // adds an analytic offset void, so the result is exactly representable. Rebuild it as a real
        // B-Rep (outer shell + void shell) and deliver its exact tessellation: that is what makes the
        // analytic volume exact to 1e-6 and STEP export a `BREP_WITH_VOIDS` instead of a
        // `FACETED_BREP` approximation (register R09/F01). Open-face shells (a tray) have no void
        // shell and stay on the mesh path; for those, inheriting the parent's analytic B-Rep would be
        // the F01 lie, so `exact_brep` is cleared explicitly (honest `FACETED_BREP` export).
        solid = match crate::exact_brep::closed_shell_exact_brep(&base_st.solid, &solid) {
            Some(exact) => tessellate_exact_brep_to_solid(&exact),
            None => {
                solid.exact_brep = None;
                solid
            }
        };
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: base_st.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn query_selector(&self, handle: u64, selector: &SemanticSelectorContract) -> Result<Vec<u32>, String> {
        let st = self.get_solid(handle)?;
        evaluate_selector(&st.solid, selector)
    }

    fn export_snapshot(
        &self,
        handle: u64,
        step_index: usize,
        feature_name: &str,
        op_kind: ConstructiveOpKind,
        span: SourceSpanContract,
    ) -> Result<ConstructiveStepSnapshot, String> {
        let st = self.get_solid(handle)?;
        // A07/A06: deliver the tolerance-driven tessellation of the exact B-Rep (when there is
        // one) and keep its measured chord/volume report on the handle. The ghost/tool body is
        // never delivered as a part, so it keeps the internal mesh.
        let (main_mesh, facet_report) = self.delivery_tessellation(handle, &st.solid);
        if let Some(report) = facet_report {
            self.store_facet_tolerance_report(handle, report);
        }
        let ghost_mesh = st.ghost.as_ref().map(tessellate_brep_solid);
        let mut faces = to_face_metadata(&st.solid.faces);
        let mut edges = to_edge_metadata(&st.solid.edges);
        // WP-18.3: the snapshot carries the TNP names of this handle version in both channels, so a
        // stored selection can be re-bound after a rebuild (see `GeometryKernelTrait::
        // rebind_persistent_ids`).
        stamp_face_persistent_ids(&st.solid, &mut faces)?;
        stamp_edge_persistent_ids(&st.solid, &mut edges)?;
        // WP-S8 review B2: audit the delivered triangles themselves. A solid whose B-Rep claims a
        // closed body but whose delivered mesh is open must not be reported as watertight; the
        // gap is disclosed in `representation_honesty` as well (see below).
        let delivered_open_edges = if st.solid.is_watertight {
            Self::delivered_mesh_boundary_edge_count(&main_mesh)
        } else {
            0
        };

        // D-023 / contract D17: the snapshot must carry the representation honesty of its result.
        // A feature that degraded the geometry (the analytic fillet's faceted blend, a reduced
        // radius) stored the record on the handle; otherwise a body with an `exact_brep` is the
        // closed-form analytic representation, and a body without one is a faceted approximation
        // that must say so instead of claiming an exact B-Rep.
        let mut honesty = self.representation_honesty(handle).unwrap_or_else(|| {
            if st.solid.exact_brep.is_some() {
                RepresentationHonesty::exact(RepresentationKind::AnalyticExact, AccuracyContract::exact())
            } else {
                RepresentationHonesty::degraded(
                    RepresentationKind::FacetedBrep,
                    AccuracyContract::approximate(
                        crate::exact_tessellator::EXACT_TESSELLATION_CHORD_TOL_MM,
                        AccuracyUnit::Millimeter,
                    ),
                    format!(
                        "the analytic backend produced a faceted body ({} faces, no exact B-Rep): the \
                         curved geometry is a triangle mesh within {:.3} mm chord deviation, not the \
                         closed-form surface, so the STEP export can only be FACETED_BREP",
                        st.solid.faces.len(),
                        crate::exact_tessellator::EXACT_TESSELLATION_CHORD_TOL_MM
                    ),
                )
                .unwrap_or_else(|_| {
                    RepresentationHonesty::exact(RepresentationKind::AnalyticExact, AccuracyContract::exact())
                })
            }
        });
        if delivered_open_edges > 0 && !honesty.degraded {
            honesty = RepresentationHonesty::degraded(
                RepresentationKind::AnalyticExact,
                AccuracyContract::exact(),
                format!(
                    "the exact B-Rep is closed, but the delivered tessellation is not: {} boundary \
                     edge(s) (B-spline/loft faces sample their boundary with a grid that does not \
                     reproduce the adjacent face's loop). Snapshot mesh and STL are the same open \
                     triangles; the STEP export keeps the exact B-Rep as the authority.",
                    delivered_open_edges
                ),
            )
            .unwrap_or(honesty);
        }

        let mut snapshot = ConstructiveStepSnapshot {
            step_index,
            feature_name: feature_name.to_string(),
            op_kind,
            source_span: span,
            volume_before_mm3: st.volume_before_mm3,
            volume_after_mm3: st.solid.volume_mm3,
            volume_delta_mm3: st.solid.volume_mm3 - st.volume_before_mm3,
            surface_area_mm2: st.solid.surface_area_mm2,
            center_of_mass_mm: st.solid.center_of_mass,
            bbox_min_mm: st.solid.bbox_min,
            bbox_max_mm: st.solid.bbox_max,
            is_watertight: st.solid.is_watertight,
            execution_time_ms: st.execution_time_ms,
            main_solid_mesh: main_mesh,
            ghost_tool_mesh: ghost_mesh,
            faces,
            edges,
            healing_warning: st.warning.clone(),
            // Filled by `set_mass_properties` below: the analytic kernel has *no* second-moment
            // integrator, so its inertia is always `None` + an explicit reason (contract D5),
            // while its closed-form volume gives an exact mass as soon as a density is assigned.
            density_kg_m3: None,
            mass_kg: None,
            inertia_world_origin_kg_m2: None,
            inertia_components_kg_m2: None,
            mass_property_accuracy: None,
            mass_property_note: None,
            density_source: None,
            representation_honesty: Some(honesty),
            // Contract v3.7 D20.1: the tolerance model the kernel recorded for this handle. The
            // stored topological record is read from the B-Rep and kept separate from the decision
            // tolerance (module docs of `crate::tolerance`).
            tolerances: self.tolerance_model(handle).map(|model| {
                let stored = crate::tolerance::ToleranceModel::stored_topology_tolerance_mm(&st.solid);
                model.to_contract(stored)
            }),
        };
        // WP-D1 / M07: an explicitly assigned density is used as-is; with no assignment the
        // documented default material (structural steel) is used and labelled as an assumption.
        let (density_kg_m3, density_source) = match self.mass_density_kg_m3() {
            Some(density) => (Some(density), MaterialDensitySource::Assigned),
            None => (
                Some(DEFAULT_MATERIAL_DENSITY_KG_M3),
                MaterialDensitySource::AssumedDefault,
            ),
        };
        snapshot.set_mass_properties(st.solid.volume_mm3, None, density_kg_m3, density_source);
        Ok(snapshot)
    }

    fn set_mass_density_kg_m3(&self, density_kg_m3: Option<f64>) -> Result<(), String> {
        if let Some(density) = density_kg_m3 {
            if !density.is_finite() || density <= 0.0 {
                return Err(format!("mass density must be finite and > 0 kg/m³, got {density}"));
            }
        }
        *self.mass_density_kg_m3.write().unwrap() = density_kg_m3;
        Ok(())
    }

    fn mass_density_kg_m3(&self) -> Option<f64> {
        *self.mass_density_kg_m3.read().unwrap()
    }

    fn solid_metrics(&self, handle: u64) -> Result<SolidMetricsContract, String> {
        let st = self.get_solid(handle)?;
        let solid = &st.solid;
        Ok(SolidMetricsContract {
            volume_mm3: solid.volume_mm3,
            surface_area_mm2: solid.surface_area_mm2,
            centroid_mm: solid.center_of_mass,
            bbox_min_mm: solid.bbox_min,
            bbox_max_mm: solid.bbox_max,
            // The analytic kernel has no mass-property integrator. Contract D5: `None` means
            // "this backend does not provide inertia"; never substitute an all-zero matrix.
            // Ask the OCCT backend when inertia is required.
            inertia_world_origin_unit_density: None,
            is_watertight: solid.is_watertight,
        })
    }

    fn solid_mesh(&self, handle: u64) -> Result<TessellatedSolidContract, String> {
        let st = self.get_solid(handle)?;
        let (mesh, facet_report) = self.delivery_tessellation(handle, &st.solid);
        if let Some(report) = facet_report {
            self.store_facet_tolerance_report(handle, report);
        }
        Ok(mesh)
    }

    fn face_metadata(&self, handle: u64) -> Result<Vec<FaceMetadataContract>, String> {
        let st = self.get_solid(handle)?;
        let mut faces = to_face_metadata(&st.solid.faces);
        stamp_face_persistent_ids(&st.solid, &mut faces)?;
        Ok(faces)
    }

    fn edge_metadata(&self, handle: u64) -> Result<Vec<EdgeMetadataContract>, String> {
        let st = self.get_solid(handle)?;
        let mut edges = to_edge_metadata(&st.solid.edges);
        stamp_edge_persistent_ids(&st.solid, &mut edges)?;
        Ok(edges)
    }

    fn tolerance_report(&self, handle: u64) -> Result<aether_contracts::ToleranceReportContract, String> {
        // WP-K9 / R24 (contract v3.7 D20.1): refuse an unknown handle instead of reporting the
        // backend default for a body that does not exist.
        let st = self.get_solid(handle)?;
        let model = self
            .tolerance_model(handle)
            .ok_or_else(|| format!("tolerance_report: no tolerance model recorded for handle {handle}"))?;
        let stored = crate::tolerance::ToleranceModel::stored_topology_tolerance_mm(&st.solid);
        let report = model.to_contract(stored);
        report.validate()?;
        Ok(report)
    }

    fn sew_solid(
        &self,
        handle: u64,
        target_tolerance_mm: f64,
    ) -> Result<(u64, aether_contracts::SewReportContract), String> {
        let (new_handle, report) = self.sew_solid_report(handle, target_tolerance_mm)?;
        let contract = report.to_contract();
        contract.validate()?;
        Ok((new_handle, contract))
    }

    fn write_step(&self, handle: u64) -> Result<Vec<u8>, String> {
        let st = self.get_solid(handle)?;
        // S02/S15: a degenerate body gets no export bytes and no "successful" channel answer.
        // Refuse with the reason instead of emitting a legal-looking empty Part 21 file.
        crate::step_io::validate_step_exportable_solid(&st.solid)?;
        let stp_text = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&st.solid);
        Ok(stp_text.into_bytes())
    }

    fn read_step(&self, bytes: &[u8]) -> Result<u64, String> {
        let t0 = Instant::now();
        let text =
            std::str::from_utf8(bytes).map_err(|e| format!("read_step: the STEP payload is not valid UTF-8: {e}"))?;
        let exact = StepPart21Parser::parse_stp_to_solid(text)?;
        let solid = tessellate_exact_brep_to_solid(&exact);
        // Contract D9 decision 3: the analytic parser returns a *silently empty* solid for
        // geometry it cannot reconstruct (every CADRUM-written STEP lands here with volume 0 and
        // no faces). Refuse that instead of reporting a successful import.
        if solid.volume_mm3 <= 0.0 || solid.faces.is_empty() {
            return Err(format!(
                "read_step: the analytic parser produced an empty solid (volume_mm3={}, faces={}); \
                 refusing to report a successful import (contract D9 decision 3)",
                solid.volume_mm3,
                solid.faces.len()
            ));
        }
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }
}
