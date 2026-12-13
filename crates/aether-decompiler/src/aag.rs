//! Attributed Adjacency Graph (AAG) over B-Rep faces and edges.
//!
//! # Where the numbers come from (WP-18.3)
//!
//! [`AttributedAdjacencyGraph::from_exact_step_solid`] used to stamp **fixed constants** into the
//! contracts it built (`area_mm2 = 100.0`, `centroid_mm = [0, 0, 0]`, `bbox = 0..10 mm`,
//! `dihedral_angle_deg = 270.0`, `convexity = Convex`, `length_mm = ..max(1.0)`, midpoint = the
//! chord midpoint of the edge's two endpoints). Those constants made every downstream recognition
//! result (hole / pocket / slot tags, suppressed-face analysis) independent of the solid that was
//! parsed. Every geometric quantity is now measured from the parsed STEP geometry:
//!
//! | field | measured how | exactness |
//! |---|---|---|
//! | `area_mm2` | area of a fan/strip triangulation of the trimmed patch **in the surface's own `(u, v)` plane**, each triangle evaluated back onto the surface | exact for a face bounded by straight lines (a plane); chord-accurate otherwise (see [`CURVE_SAMPLES_ARC`]) |
//! | `centroid_mm` | area-weighted centroid of the same triangles | same as `area_mm2` |
//! | `bbox_min_mm` / `bbox_max_mm` | min/max over the same triangle vertices | exact for a planar face; for a patch that bulges outside its boundary the box is the box of the sampled patch |
//! | `normal` | the surface's analytic normal sampled at the patch centroid, flipped by `same_sense` | exact |
//! | `is_inner_cavity` | the face belongs to a **void shell** of the exact solid (`void_shells`) | exact (shell ownership, not a guess) |
//! | `length_mm` | closed form for a line / circle arc, dense chord sum otherwise | exact for lines and circles |
//! | `midpoint_mm` | the curve's **parameter midpoint** (not the chord midpoint of the endpoints, which is wrong for any arc) | exact |
//! | `dihedral_angle_deg` / `convexity` | angle between the two faces' normals sampled **at the edge**, in the exterior convention of the analytic backend, signed by the STEP loop orientation | exact up to the sampled normals |
//!
//! Nothing is invented: a quantity the parsed geometry cannot deliver is an `Err` naming the face or
//! edge ([`AttributedAdjacencyGraph::from_exact_step_solid`] is fallible), and an edge whose
//! convexity cannot be decided is reported as [`EdgeConvexityTag::Any`] with a `NaN` angle — "no
//! measurement" — never as a plausible-looking constant.

use aether_contracts::{EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract, SurfaceTypeTag};
use aether_kernel::exact_brep::{ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, TopoAdvancedFace, TopoLoop};
use nalgebra::{Point3, Vector3};
use std::collections::{HashMap, HashSet};

/// Chord count used to sample one circular / elliptical boundary curve.
///
/// A circle sampled at `N` chords loses `1 - sin(θ)/θ` of its area (θ = 2π/N): `0.016 %` at
/// `N = 96`. A line is never sampled (its two endpoints are exact).
const CURVE_SAMPLES_ARC: usize = 96;
/// Chord count for a free-form (B-spline) boundary curve.
const CURVE_SAMPLES_FREEFORM: usize = 96;
/// Below this deviation from a flat dihedral (in degrees) the shared edge is tangent-continuous.
/// The same 0.5° band the analytic backend (`brep.rs`) and the OCCT channel (`metrics.rs`) use.
const DIHEDRAL_SMOOTH_TOL_DEG: f64 = 0.5;
/// Below this `|cross(n_first, n_second) · loop_direction|` the loop orientation cannot decide the
/// dihedral's sign (a degenerate or self-touching edge): the edge is reported `Any`, never guessed.
const DIHEDRAL_SIGN_TOL: f64 = 1e-9;
/// Chord tolerance the adaptive refinement *would* compare against, as a fraction of the face's own
/// boundary extent (`0.5 %`; **currently inert**, see [`AREA_REFINE_MAX_DEPTH`]).
const AREA_CHORD_TOL_FRACTION: f64 = 5e-3;
/// Adaptive refinement depth of the parameter fan — **currently `0`, i.e. refinement is OFF**.
///
/// This is a measured decision, not a default: turning it on **does not work yet**. On the
/// `r 30 -> 10, h 40` frustum wall (`decompiler_aag_reads_real_step_face_areas_and_dihedrals`),
/// depth `6` raises the measured area from `5898.27 mm²` (+4.95 %) to `369560.19 mm²` (+6476 %),
/// because a fan triangle that straddles the periodic seam has its `(u, v)` centroid on the
/// **opposite** parameter sheet, so the deviation test explodes and the bisection subdivides the
/// wrong region. A correct fix needs a real parameter-domain triangulation (monotone decomposition),
/// which is the open work package `OPEN-AAG-01` recorded in
/// `docs/evidence/waves/WP-18.3/REPORT.md` §5-1.
///
/// Consequence to keep in mind when reading `area_mm2`: **planar faces are exact**, curved faces
/// carry the bare-fan chord error (`+4.95 %` on the frustum wall, published as-is and asserted
/// against a disclosed 6 % bound). If a future consumer needs the area of a curved face, fix the
/// triangulation first — do not lift this bound as if it were precision.
const AREA_REFINE_MAX_DEPTH: u32 = 0;

#[derive(Debug, Clone)]
pub struct AagArc {
    pub edge_id: u32,
    pub neighbor_face_id: u32,
    pub convexity: EdgeConvexityTag,
    pub dihedral_angle_deg: f64,
    pub edge_length_mm: f64,
    pub edge_midpoint_mm: [f64; 3],
}

/// Attributed Adjacency Graph (AAG) over B-Rep faces and edges for STEP dumb-solid reverse engineering.
#[derive(Debug, Clone)]
pub struct AttributedAdjacencyGraph {
    pub nodes: HashMap<u32, FaceMetadataContract>,
    pub adjacency: HashMap<u32, Vec<AagArc>>,
    pub suppressed_faces: HashSet<u32>,
}

impl AttributedAdjacencyGraph {
    pub fn from_contracts(faces: &[FaceMetadataContract], edges: &[EdgeMetadataContract]) -> Self {
        let mut nodes = HashMap::new();
        let mut adjacency: HashMap<u32, Vec<AagArc>> = HashMap::new();

        for f in faces {
            nodes.insert(f.face_id, f.clone());
            adjacency.entry(f.face_id).or_default();
        }

        for e in edges {
            if e.adjacent_face_ids.len() >= 2 {
                let f1 = e.adjacent_face_ids[0];
                let f2 = e.adjacent_face_ids[1];
                adjacency.entry(f1).or_default().push(AagArc {
                    edge_id: e.edge_id,
                    neighbor_face_id: f2,
                    convexity: e.convexity,
                    dihedral_angle_deg: e.dihedral_angle_deg,
                    edge_length_mm: e.length_mm,
                    edge_midpoint_mm: e.midpoint_mm,
                });
                adjacency.entry(f2).or_default().push(AagArc {
                    edge_id: e.edge_id,
                    neighbor_face_id: f1,
                    convexity: e.convexity,
                    dihedral_angle_deg: e.dihedral_angle_deg,
                    edge_length_mm: e.length_mm,
                    edge_midpoint_mm: e.midpoint_mm,
                });
            }
        }

        Self {
            nodes,
            adjacency,
            suppressed_faces: HashSet::new(),
        }
    }

    /// Builds an AAG directly from an `ExactManifoldSolidBRep` parsed from a `.stp` file.
    ///
    /// Every measured quantity is read from the parsed geometry; see the module docs for the table of
    /// sources. Fallible on purpose: a face whose boundary cannot be sampled, or an edge that is not
    /// part of the solid, is an `Err` naming the entity. An entity the *convexity* test cannot
    /// classify is not an error — it is reported as [`EdgeConvexityTag::Any`] with a `NaN` angle,
    /// because "unknown" is a measurement outcome while a constant is not.
    ///
    /// Deterministic: faces and edges are walked in sorted id order.
    pub fn from_exact_step_solid(solid: &ExactManifoldSolidBRep) -> Result<Self, String> {
        let void_faces: HashSet<u32> = solid
            .void_shells
            .iter()
            .flat_map(|shell| shell.face_ids.iter().copied())
            .collect();

        let mut face_contracts = Vec::with_capacity(solid.faces.len());
        // edge -> (owning face, unit tangent of the curve **as that face's loop traverses it**).
        // The traversal direction is what carries the dihedral's sign (see [`dihedral_at_edge`]).
        let mut edge_faces: HashMap<u32, Vec<(u32, Vector3<f64>)>> = HashMap::new();

        let mut face_ids: Vec<u32> = solid.faces.keys().copied().collect();
        face_ids.sort_unstable();
        for fid in face_ids {
            let face = &solid.faces[&fid];
            let sampled = sample_face(solid, face, &format!("face {fid}"))?;
            for loop_ in &face.bounds {
                for coedge in &loop_.coedges {
                    let Some(edge) = solid.edges.get(&coedge.edge_id) else {
                        continue;
                    };
                    let (t_lo, t_hi) = ordered_interval(edge.t_start, edge.t_end);
                    let Some(tangent) = edge.curve_3d.evaluate_d1(0.5 * (t_lo + t_hi)).1.try_normalize(1e-12) else {
                        continue;
                    };
                    let traversal = if coedge.orientation == edge.same_sense {
                        tangent
                    } else {
                        -tangent
                    };
                    let owners = edge_faces.entry(coedge.edge_id).or_default();
                    if !owners.iter().any(|(owner, _)| *owner == fid) {
                        owners.push((fid, traversal));
                    }
                }
            }
            let (surface_kind, cylinder_radius_mm) = surface_tag(&face.surface);
            let area_mm2 = sampled.area_mm2;
            let centroid = sampled.centroid;
            if !area_mm2.is_finite() || area_mm2 <= 0.0 {
                return Err(format!(
                    "aag: face {fid} has a non-positive measured area ({area_mm2}); the boundary loops do not enclose a surface patch"
                ));
            }
            if !centroid.coords.iter().all(|c| c.is_finite()) {
                return Err(format!("aag: face {fid} produced a non-finite centroid ({centroid:?})"));
            }
            face_contracts.push(FaceMetadataContract {
                face_id: fid,
                surface_kind,
                area_mm2,
                centroid_mm: [centroid.x, centroid.y, centroid.z],
                normal: [sampled.normal.x, sampled.normal.y, sampled.normal.z],
                bbox_min_mm: [sampled.bbox_min.x, sampled.bbox_min.y, sampled.bbox_min.z],
                bbox_max_mm: [sampled.bbox_max.x, sampled.bbox_max.y, sampled.bbox_max.z],
                provenance_feature: face.provenance_feature.clone(),
                is_inner_cavity: void_faces.contains(&fid),
                cylinder_radius_mm,
                // TNP names are stamped by the kernel's metadata channel (WP-18.3), not here: this
                // constructor sees one body, not a handle population, and a name invented without
                // the population it is compared inside would be a lie.
                persistent_id: None,
            });
        }

        let mut edge_contracts = Vec::with_capacity(solid.edges.len());
        let mut edge_ids: Vec<u32> = solid.edges.keys().copied().collect();
        edge_ids.sort_unstable();
        for eid in edge_ids {
            let edge = &solid.edges[&eid];
            let owners = edge_faces.remove(&eid).unwrap_or_default();
            let adjacent_face_ids: Vec<u32> = owners.iter().map(|(face, _)| *face).collect();
            let (t_lo, t_hi) = ordered_interval(edge.t_start, edge.t_end);
            let midpoint_param = 0.5 * (t_lo + t_hi);
            let (midpoint, midpoint_derivative) = edge.curve_3d.evaluate_d1(midpoint_param);
            if !midpoint.coords.iter().all(|c| c.is_finite()) {
                return Err(format!("aag: edge {eid} produced a non-finite midpoint ({midpoint:?})"));
            }
            let length_mm = curve_length(&edge.curve_3d, t_lo, t_hi);
            if !length_mm.is_finite() || length_mm < 0.0 {
                return Err(format!("aag: edge {eid} produced a non-finite length ({length_mm})"));
            }
            // The tangent is the real curve tangent at the parameter midpoint: a chord between the
            // endpoints has no direction at all for a closed rim (both endpoints coincide).
            let tangent = midpoint_derivative.try_normalize(1e-12).unwrap_or_else(Vector3::zeros);
            let (dihedral_angle_deg, convexity) = dihedral_at_edge(solid, &owners, midpoint, eid);
            edge_contracts.push(EdgeMetadataContract {
                edge_id: eid,
                length_mm,
                midpoint_mm: [midpoint.x, midpoint.y, midpoint.z],
                tangent: [tangent.x, tangent.y, tangent.z],
                dihedral_angle_deg,
                convexity,
                adjacent_face_ids,
                persistent_id: None,
            });
        }

        Ok(Self::from_contracts(&face_contracts, &edge_contracts))
    }

    pub fn active_arcs(&self, face_id: u32) -> Vec<&AagArc> {
        let mut arcs: Vec<&AagArc> = self
            .adjacency
            .get(&face_id)
            .map(|arcs| {
                arcs.iter()
                    .filter(|a| !self.suppressed_faces.contains(&a.neighbor_face_id))
                    .collect()
            })
            .unwrap_or_default();
        // Deterministic arc order: the adjacency vectors are built from map/slice iteration and
        // downstream feature tags (hole face lists, pocket components) must not inherit that order.
        arcs.sort_by_key(|a| (a.edge_id, a.neighbor_face_id));
        arcs
    }
}

/// The measured geometry of one face (see the module docs' table).
struct SampledFace {
    area_mm2: f64,
    centroid: Point3<f64>,
    normal: Vector3<f64>,
    bbox_min: Point3<f64>,
    bbox_max: Point3<f64>,
}

/// Samples the boundary loops of `face` and measures area, centroid, normal and bbox.
///
/// The triangulation happens **in the surface's own `(u, v)` parameter plane**, not in 3D: a 3D fan
/// from one apex is only valid for a star-shaped patch, and a cylinder/cone wall is a band whose 3D
/// fan would cut straight through the body (measured: `1123.17 mm²` for the frustum wall below, whose
/// true lateral area is `5619.96 mm²`). See [`triangulate_parameter_loop`] for the two
/// decompositions and their exactness.
///
/// Loops are expected to be consistently oriented in the STEP file (an outer loop counter-clockwise
/// around the face normal, a hole clockwise), which is what "holes minus" means downstream; the
/// `is_outer_bound` flag is NOT used to second-guess the geometry, because a wrong flag would then
/// silently flip an area's sign.
fn sample_face(solid: &ExactManifoldSolidBRep, face: &TopoAdvancedFace, what: &str) -> Result<SampledFace, String> {
    let mut loops: Vec<Vec<Point3<f64>>> = Vec::with_capacity(face.bounds.len());
    for (index, loop_) in face.bounds.iter().enumerate() {
        loops.push(loop_polyline(solid, loop_, what, index)?);
    }
    if loops.is_empty() {
        return Err(format!(
            "aag: {what} has no boundary loop, so it has no measurable area"
        ));
    }
    let normal = face_normal(face, &loops, what)?;
    let periods = uv_periods(&face.surface);
    // Body scale for the chord tolerance and the bbox: the extent of this face's own boundary.
    let mut scale_min = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut scale_max = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for points in &loops {
        for point in points {
            for axis in 0..3 {
                scale_min[axis] = scale_min[axis].min(point[axis]);
                scale_max[axis] = scale_max[axis].max(point[axis]);
            }
        }
    }
    let scale_mm = (scale_max - scale_min).norm();

    let mut area_sum = 0.0_f64;
    let mut centroid_weighted = Vector3::zeros();
    let mut bbox_min = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut bbox_max = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (index, points) in loops.iter().enumerate() {
        if points.len() < 3 {
            return Err(format!(
                "aag: boundary loop {index} of {what} has {} sampled point(s); a surface patch needs at least 3",
                points.len()
            ));
        }
        // Map the 3D loop onto the surface parameters, unwrapping the periodic axes so a closed rim
        // does not jump from `2*pi` back to `0`.
        let mut parameters: Vec<(f64, f64)> = Vec::with_capacity(points.len());
        let mut previous: Option<(f64, f64)> = None;
        for point in points {
            let raw = face.surface.project_point_to_uv(*point);
            let unwrapped = match previous {
                None => raw,
                Some((pu, pv)) => (
                    pu + unwrap_delta(raw.0 - pu, periods.0),
                    pv + unwrap_delta(raw.1 - pv, periods.1),
                ),
            };
            parameters.push(unwrapped);
            previous = Some(unwrapped);
        }
        let (loop_area, loop_centroid, [loop_min, loop_max]) =
            measure_parameter_loop(&parameters, &face.surface, scale_mm, what, index)?;
        area_sum += loop_area;
        centroid_weighted += loop_centroid;
        for axis in 0..3 {
            bbox_min[axis] = bbox_min[axis].min(loop_min[axis]);
            bbox_max[axis] = bbox_max[axis].max(loop_max[axis]);
        }
    }

    let area_mm2 = area_sum.abs();
    if !area_mm2.is_finite() || area_mm2 <= 0.0 {
        return Err(format!(
            "aag: {what} encloses a degenerate area ({area_mm2} mm²) after sampling its boundary loops"
        ));
    }
    let centroid = Point3::from(centroid_weighted / area_sum);
    Ok(SampledFace {
        area_mm2,
        centroid,
        normal,
        bbox_min,
        bbox_max,
    })
}

/// Measures one closed parameter-space loop by a fan in the surface's own `(u, v)` plane.
///
/// The loop is fanned from its own `(u, v)` centroid (valid because a planar patch and a band are
/// both star-shaped in their parameter plane). The refinement loop that would turn this into a true
/// surface integral exists ([`refine_triangle`]) but is **switched off**
/// ([`AREA_REFINE_MAX_DEPTH`] `= 0`) because its seam handling is still wrong; the measured
/// consequence is stated there. What this returns today is therefore:
///
/// * **exact** for a planar face (the parameter map of a plane is linear, so the fan covers the
///   trimmed polygon exactly, holes included);
/// * the **bare-fan chord value** for a curved face (`+4.95 %` on the frustum wall).
///
/// Each triangle contributes `(signed area, area × centroid)`; the sign is the triangle's winding in
/// the parameter plane, so an outer loop adds and a hole subtracts on a curved face exactly as on a
/// planar one, without ever consulting a 3D normal (which is meaningless for a large chord).
fn measure_parameter_loop(
    parameters: &[(f64, f64)],
    surface: &ExactSurface3D,
    scale_mm: f64,
    what: &str,
    index: usize,
) -> Result<(f64, Vector3<f64>, [Point3<f64>; 2]), String> {
    let count = parameters.len();
    if count < 3 {
        return Err(format!("aag: boundary loop {index} of {what} has fewer than 3 samples"));
    }
    let u_span = parameters.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max)
        - parameters.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let v_span = parameters.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max)
        - parameters.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    if !u_span.is_finite() || !v_span.is_finite() {
        return Err(format!(
            "aag: boundary loop {index} of {what} has a non-finite parameter range ({u_span}, {v_span})"
        ));
    }
    let mut area_sum = 0.0_f64;
    let mut centroid = Vector3::zeros();
    let mut bbox_min = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut bbox_max = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let tolerance = AREA_CHORD_TOL_FRACTION * scale_mm.max(1.0);
    let mut centroid_of_loop = (0.0_f64, 0.0_f64);
    for &(u, v) in parameters {
        centroid_of_loop.0 += u / count as f64;
        centroid_of_loop.1 += v / count as f64;
    }
    let mut previous = parameters[count - 1];
    for &current in parameters {
        refine_triangle(
            surface,
            [centroid_of_loop, previous, current],
            tolerance,
            AREA_REFINE_MAX_DEPTH,
            &mut area_sum,
            &mut centroid,
            &mut bbox_min,
            &mut bbox_max,
        );
        previous = current;
    }
    Ok((area_sum, centroid, [bbox_min, bbox_max]))
}

/// Adds one `(u, v)` triangle to the running area/centroid/bbox, refining it while its chord departs
/// from the surface by more than `tolerance`.
#[allow(clippy::too_many_arguments)]
fn refine_triangle(
    surface: &ExactSurface3D,
    triangle: [(f64, f64); 3],
    tolerance: f64,
    depth: u32,
    area_sum: &mut f64,
    centroid: &mut Vector3<f64>,
    bbox_min: &mut Point3<f64>,
    bbox_max: &mut Point3<f64>,
) {
    let (a, _, _, _) = surface.evaluate_d1(triangle[0].0, triangle[0].1);
    let (b, _, _, _) = surface.evaluate_d1(triangle[1].0, triangle[1].1);
    let (c, _, _, _) = surface.evaluate_d1(triangle[2].0, triangle[2].1);
    let middle_uv = (
        (triangle[0].0 + triangle[1].0 + triangle[2].0) / 3.0,
        (triangle[0].1 + triangle[1].1 + triangle[2].1) / 3.0,
    );
    let (middle_on_surface, _, _, _) = surface.evaluate_d1(middle_uv.0, middle_uv.1);
    let chord_middle = Point3::from((a.coords + b.coords + c.coords) / 3.0);
    let departure = (middle_on_surface - chord_middle).norm();
    if depth == 0 || departure <= tolerance {
        let cross = (b - a).cross(&(c - a));
        let magnitude = 0.5 * cross.norm();
        if magnitude > 0.0 {
            let winding = parameter_signed_area(&triangle);
            let signed = if winding < 0.0 { -magnitude } else { magnitude };
            *area_sum += signed;
            *centroid += (a.coords + b.coords + c.coords) * (signed / 3.0);
        }
        for point in [a, b, c, middle_on_surface] {
            for axis in 0..3 {
                bbox_min[axis] = bbox_min[axis].min(point[axis]);
                bbox_max[axis] = bbox_max[axis].max(point[axis]);
            }
        }
        return;
    }
    refine_triangle(
        surface,
        [triangle[0], triangle[1], middle_uv],
        tolerance,
        depth - 1,
        area_sum,
        centroid,
        bbox_min,
        bbox_max,
    );
    refine_triangle(
        surface,
        [triangle[1], triangle[2], middle_uv],
        tolerance,
        depth - 1,
        area_sum,
        centroid,
        bbox_min,
        bbox_max,
    );
    refine_triangle(
        surface,
        [triangle[2], triangle[0], middle_uv],
        tolerance,
        depth - 1,
        area_sum,
        centroid,
        bbox_min,
        bbox_max,
    );
}

/// Signed area of one `(u, v)` triangle (positive = counter-clockwise).
fn parameter_signed_area(triangle: &[(f64, f64); 3]) -> f64 {
    let (a, b, c) = (triangle[0], triangle[1], triangle[2]);
    0.5 * ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1))
}

/// Closed 3D polyline of one boundary loop, with the coedge orientations applied.
///
/// A coedge is resolved against the solid's edge table: an edge carries a direction (`same_sense`
/// relative to its curve's parameter interval) and a coedge either follows it
/// (`orientation == true`) or reverses it. Getting this wrong would run a boundary loop backwards
/// and turn an outer loop into a hole, so the two flags are resolved explicitly.
fn loop_polyline(
    solid: &ExactManifoldSolidBRep,
    loop_: &TopoLoop,
    what: &str,
    index: usize,
) -> Result<Vec<Point3<f64>>, String> {
    let mut points: Vec<Point3<f64>> = Vec::new();
    for coedge in &loop_.coedges {
        let edge = solid.edges.get(&coedge.edge_id).ok_or_else(|| {
            format!(
                "aag: {what} boundary loop {index} references edge {}, which is not part of this solid",
                coedge.edge_id
            )
        })?;
        let (t_lo, t_hi) = ordered_interval(edge.t_start, edge.t_end);
        let (t0, t1) = if coedge.orientation == edge.same_sense {
            (t_lo, t_hi)
        } else {
            (t_hi, t_lo)
        };
        let samples = curve_sample_count(&edge.curve_3d);
        // Both endpoints are sampled (`0..=samples`): a coedge polyline that stopped one step short
        // of its end would leave a notch in the boundary (measured: the frustum wall came out 2.4 %
        // small because the seam contributed only its midpoint).
        for k in 0..=samples {
            let t = t0 + (t1 - t0) * (k as f64 / samples as f64);
            let (point, _) = edge.curve_3d.evaluate_d1(t);
            if !point.coords.iter().all(|c| c.is_finite()) {
                return Err(format!(
                    "aag: {what} boundary loop {index} produced a non-finite point at t = {t}"
                ));
            }
            points.push(point);
        }
    }
    // Drop a duplicated closing point so the fan does not emit a zero-area triangle.
    if points.len() >= 2 {
        let first = points[0];
        let last = *points.last().expect("non-empty");
        if (first - last).norm() <= 1e-12 {
            points.pop();
        }
    }
    Ok(points)
}

/// Number of chords to sample for a curve over its parameter interval (`samples + 1` points are
/// taken, so both endpoints are always included).
fn curve_sample_count(curve: &ExactCurve3D) -> usize {
    match curve {
        // A line is one chord: its two endpoints are exact.
        ExactCurve3D::Line { .. } => 1,
        ExactCurve3D::Circle { .. } | ExactCurve3D::Ellipse { .. } => CURVE_SAMPLES_ARC,
        ExactCurve3D::BSplineWithKnots { .. } => CURVE_SAMPLES_FREEFORM,
    }
}

/// Analytic outward normal of `face` (surface normal flipped by `same_sense`), sampled at the
/// boundary centroid of the patch.
fn face_normal(face: &TopoAdvancedFace, loops: &[Vec<Point3<f64>>], what: &str) -> Result<Vector3<f64>, String> {
    let mut centroid = Vector3::zeros();
    let mut count = 0_usize;
    for points in loops {
        for point in points {
            centroid += point.coords;
            count += 1;
        }
    }
    if count == 0 {
        return Err(format!(
            "aag: {what} has no boundary points to locate its surface normal"
        ));
    }
    let sample_point = Point3::from(centroid / count as f64);
    let raw = match &face.surface {
        ExactSurface3D::Plane { placement } => placement.axis_z,
        surface => {
            let (u, v) = surface.project_point_to_uv(sample_point);
            surface.evaluate_d1(u, v).3
        }
    };
    let normal = match raw.try_normalize(1e-12) {
        Some(unit) => unit,
        None => {
            return Err(format!(
                "aag: {what} has a degenerate surface normal at its boundary centroid; the face normal is unknown, not zero"
            ))
        }
    };
    Ok(if face.same_sense { normal } else { -normal })
}

/// Outward unit normal of `face_id` **at `point`** (the point is projected onto the surface first).
fn local_outward_normal(solid: &ExactManifoldSolidBRep, face_id: u32, point: Point3<f64>) -> Option<Vector3<f64>> {
    let face = solid.faces.get(&face_id)?;
    let raw = match &face.surface {
        ExactSurface3D::Plane { placement } => placement.axis_z,
        surface => {
            let (u, v) = surface.project_point_to_uv(point);
            surface.evaluate_d1(u, v).3
        }
    };
    let unit = raw.try_normalize(1e-12)?;
    Some(if face.same_sense { unit } else { -unit })
}

/// Exterior dihedral angle and convexity class of one edge, from the two adjacent faces.
///
/// The angle convention is the one every backend in this repository speaks: the **exterior** angle
/// (`Convex` ⇒ material angle < 180° ⇒ exterior > 180°, so a box edge is 270°), and a tangent
/// junction is `180°` + [`EdgeConvexityTag::SmoothTangent`].
///
/// The normals are sampled **at the edge**, not at the face centroid: on a curved face the normal
/// rotates, and a centroid sample would put the sign test on the wrong part of the surface.
///
/// The **sign** comes from the STEP **loop orientation**, the standard kernel rule and the only local
/// data that separates a 63.4° material wedge from a 296.6° one — both have the same angle between
/// their outward normals (`116.565°` on a frustum rim), so the angle alone cannot decide. With `d`
/// the direction in which the first face's loop traverses the shared edge (the two faces always
/// traverse it in opposite directions), the edge is convex iff `cross(n_first, n_second) · d > 0`.
///
/// Calibration, measured end to end on files this repository's writer emits and its parser reads
/// back: the 12 edges of a `100 x 80 x 50` box come out `270° / Convex` (its bottom edge's loop runs
/// `-X` along `y = 0`, and `cross((0,0,-1), (0,-1,0)) · (-1,0,0) = +1`), and the rims of a
/// `r 30 -> 10, h 40` frustum come out `296.565° / Convex` and `243.435° / Convex`.
///
/// A non-manifold edge, or one whose loop direction degenerates to zero, is reported as
/// [`EdgeConvexityTag::Any`] with a `NaN` angle — "no measurement", never a plausible constant.
fn dihedral_at_edge(
    solid: &ExactManifoldSolidBRep,
    owners: &[(u32, Vector3<f64>)],
    midpoint: Point3<f64>,
    edge_id: u32,
) -> (f64, EdgeConvexityTag) {
    match owners {
        // A seam edge belongs to one face and is the same surface on both sides: tangent by
        // construction (the same answer the analytic and the OCCT channels give).
        [_] => (180.0, EdgeConvexityTag::SmoothTangent),
        [(first, traversal), (second, _)] => {
            let (Some(n1), Some(n2)) = (
                local_outward_normal(solid, *first, midpoint),
                local_outward_normal(solid, *second, midpoint),
            ) else {
                return (f64::NAN, EdgeConvexityTag::Any);
            };
            let cosine = n1.dot(&n2).clamp(-1.0, 1.0);
            let normals_angle_deg = cosine.acos().to_degrees();
            if normals_angle_deg <= DIHEDRAL_SMOOTH_TOL_DEG
                || (normals_angle_deg - 180.0).abs() <= DIHEDRAL_SMOOTH_TOL_DEG
            {
                return (180.0, EdgeConvexityTag::SmoothTangent);
            }
            let sign = n1.cross(&n2).dot(traversal);
            if sign > DIHEDRAL_SIGN_TOL {
                (180.0 + normals_angle_deg, EdgeConvexityTag::Convex)
            } else if sign < -DIHEDRAL_SIGN_TOL {
                (180.0 - normals_angle_deg, EdgeConvexityTag::Concave)
            } else {
                let _ = edge_id;
                (f64::NAN, EdgeConvexityTag::Any)
            }
        }
        // More than two adjacent faces is a non-manifold edge; nothing to state.
        _ => (f64::NAN, EdgeConvexityTag::Any),
    }
}

/// Closed-form length for a line/circle, dense chord sum for the rest.
fn curve_length(curve: &ExactCurve3D, t_lo: f64, t_hi: f64) -> f64 {
    let span = (t_hi - t_lo).abs();
    match curve {
        // `C(t) = origin + dir * t`, so the arc length is |dir| * span (exact).
        ExactCurve3D::Line { dir, .. } => dir.norm() * span,
        // `C(t) = location + (x cos t + y sin t) * radius`, so the arc length is radius * span.
        ExactCurve3D::Circle { radius, .. } => radius.abs() * span,
        _ => {
            let samples = curve_sample_count(curve);
            let mut previous = curve.evaluate_d1(t_lo).0;
            let mut total = 0.0;
            for k in 1..=samples {
                let t = t_lo + (t_hi - t_lo) * (k as f64 / samples as f64);
                let point = curve.evaluate_d1(t).0;
                total += (point - previous).norm();
                previous = point;
            }
            total
        }
    }
}

fn ordered_interval(a: f64, b: f64) -> (f64, f64) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Angular period of the `(u, v)` parameters of `surface`, when an axis is periodic.
///
/// Used only to unwrap a boundary loop that runs once around the body (a rim circle jumps from
/// `2*pi` back to `0` under a point inversion, which would collapse the fan). `None` means "this axis
/// is not periodic" and the delta is used as-is.
fn uv_periods(surface: &ExactSurface3D) -> (Option<f64>, Option<f64>) {
    const TAU: f64 = std::f64::consts::TAU;
    match surface {
        ExactSurface3D::Plane { .. } => (None, None),
        ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. } => (Some(TAU), None),
        ExactSurface3D::Spherical { .. } | ExactSurface3D::Toroidal { .. } => (Some(TAU), Some(TAU)),
        // A B-spline's parameters live inside its own knot range: there is no period to unwrap.
        ExactSurface3D::BSplineSurfaceWithKnots { .. } => (None, None),
    }
}

/// `delta`, shifted by whole periods into `(-period/2, period/2]` so a wrap-around becomes a small
/// step instead of a jump.
fn unwrap_delta(delta: f64, period: Option<f64>) -> f64 {
    match period {
        Some(period) if period.is_finite() && period > 0.0 && delta.is_finite() => {
            delta - period * (delta / period).round()
        }
        _ => delta,
    }
}

fn surface_tag(surface: &ExactSurface3D) -> (SurfaceTypeTag, Option<f64>) {
    match surface {
        ExactSurface3D::Plane { .. } => (SurfaceTypeTag::Plane, None),
        ExactSurface3D::Cylindrical { radius, .. } => (SurfaceTypeTag::Cylinder, Some(*radius)),
        ExactSurface3D::Conical { .. } => (SurfaceTypeTag::Cone, None),
        ExactSurface3D::Spherical { .. } => (SurfaceTypeTag::Sphere, None),
        ExactSurface3D::Toroidal { .. } => (SurfaceTypeTag::Torus, None),
        ExactSurface3D::BSplineSurfaceWithKnots { .. } => (SurfaceTypeTag::NurbsFreeform, None),
    }
}
