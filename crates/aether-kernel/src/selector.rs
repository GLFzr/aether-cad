//! Zero-TNP spatial semantic selector evaluator.
//! Dynamically evaluates spatial vectors, convexity, surface types, and provenance tags
//! with zero reliance on brittle array indices.
//!
//! # `EdgeParallel` (contract D7.7, v3 revision)
//!
//! The analytic backend classifies every edge from its exact B-Rep data and feeds the frozen
//! decision table [`aether_contracts::evaluate_edge_parallel`]:
//!
//! | class | geometric meaning here | result |
//! |---|---|---|
//! | `Straight` | `length_mm == |end - start|`, `midpoint == (start + end) / 2`, tangent along the chord | `Ok(angle <= angle_tol_deg)` (bidirectional) |
//! | `NonStraight` | a valid curve with no single direction (closed circular rim, arc, spline) | `Ok(false)` — decided, **not** `Err` |
//! | `Degenerate` | zero length or zero tangent — invalid geometry | `Err` |
//!
//! The v3 revision matters because one closed rim edge (a bored plate has two) used to make the
//! whole query an error on the OCCT backend: `edges(parallel(+Z))` must be usable on a part with a
//! through hole. Both backends now implement the same table, which is what
//! `edge_parallel_matches_analytic_backend` checks (WP-K1, register R05).
//!
//! `NormalParallel` keeps its own contract clause (D7 #4): the analytic backend decides it on the
//! stored outward normal, which is exact for planes. What changed with D7.7/v3 is only the
//! degenerate row: a zero / non-finite normal (or a zero `dir`) is an `Err` — the v2 code silently
//! substituted `+Z` here, which is a silent wrong answer, not a decision.

use aether_contracts::{
    evaluate_edge_parallel, EdgeStraightness, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use nalgebra::Vector3;
use std::collections::{HashMap, HashSet};

use crate::brep::{BRepEdge, BRepFace, BRepSolid};

/// Below this length an analytic edge is degenerate (zero length): its direction is undefined *and*
/// the geometry is invalid, so `EdgeParallel` must refuse it (contract D7.7/v3 degenerate row).
const MIN_EDGE_LENGTH_MM: f64 = 1e-9;
/// Non-zero tolerance for a direction vector coming from the contract.
const MIN_DIRECTION_LENGTH: f64 = 1e-12;
/// Relative tolerance used to decide whether the stored edge data describe one straight segment.
///
/// The exact B-Rep builder stores `length_mm == |end - start|`, `midpoint == (start + end) / 2`
/// and a unit tangent along the chord for a line edge; a curve (circle / arc / spline) violates at
/// least one of those by a macroscopic amount, so a tight relative tolerance separates the classes
/// without guessing. (Measured on the bored-plate fixture: line edges agree to ~1e-15 relative, a
/// closed rim has chord 0 and an arc's midpoint is off the chord by the sagitta.)
const STRAIGHT_REL_TOL: f64 = 1e-9;

/// Zero-TNP spatial semantic selector evaluator over the analytic B-Rep (see the module docs for the
/// `EdgeParallel` / `NormalParallel` semantics added by WP-K1).
pub fn evaluate_selector(solid: &BRepSolid, selector: &SemanticSelectorContract) -> Result<Vec<u32>, String> {
    let extreme = find_axis_extreme(&selector.predicate);
    match selector.domain {
        TopologyDomain::Faces => {
            let mut matched: Vec<(u32, f64, f64)> = Vec::new();
            for face in &solid.faces {
                if eval_face_pred(solid, face, &selector.predicate)? {
                    let score = extreme
                        .map(|(axis, _)| {
                            let ax = Vector3::from(axis).try_normalize(1e-12).unwrap_or(Vector3::z());
                            Vector3::from(face.centroid).dot(&ax)
                        })
                        .unwrap_or(face.face_id as f64);
                    matched.push((face.face_id, score, face.area_mm2));
                }
            }
            if let Some((_, top_k)) = extreme {
                matched.sort_by(|a, b| {
                    if (b.1 - a.1).abs() > 1e-3 {
                        b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                    } else {
                        b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)
                    }
                });
                matched.truncate(top_k);
            }
            Ok(matched.into_iter().map(|(id, _, _)| id).collect())
        }
        TopologyDomain::Edges => {
            let face_map: HashMap<u32, &BRepFace> = solid.faces.iter().map(|f| (f.face_id, f)).collect();
            let mut matched: Vec<(u32, f64, f64)> = Vec::new();
            for edge in &solid.edges {
                if eval_edge_pred(solid, &face_map, edge, &selector.predicate)? {
                    let score = extreme
                        .map(|(axis, _)| {
                            let ax = Vector3::from(axis).try_normalize(1e-12).unwrap_or(Vector3::z());
                            Vector3::from(edge.midpoint).dot(&ax)
                        })
                        .unwrap_or(edge.edge_id as f64);
                    matched.push((edge.edge_id, score, edge.length_mm));
                }
            }
            if let Some((_, top_k)) = extreme {
                matched.sort_by(|a, b| {
                    if (b.1 - a.1).abs() > 1e-3 {
                        b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                    } else {
                        b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)
                    }
                });
                matched.truncate(top_k);
            }
            Ok(matched.into_iter().map(|(id, _, _)| id).collect())
        }
        TopologyDomain::Vertices => {
            let mut ids = Vec::new();
            for (idx, v) in solid.vertices.iter().enumerate() {
                if eval_vertex_pred(*v, &selector.predicate) {
                    ids.push((idx + 1) as u32);
                }
            }
            Ok(ids)
        }
    }
}

fn find_axis_extreme(pred: &SemanticPredicateContract) -> Option<([f64; 3], usize)> {
    match pred {
        SemanticPredicateContract::AxisExtreme { axis, top_k } => Some((*axis, *top_k)),
        SemanticPredicateContract::And(list) => list.iter().find_map(find_axis_extreme),
        _ => None,
    }
}

/// Normalises a direction from the contract. A zero or non-finite direction is a caller error, never
/// a silent fallback to `+Z` / `+X` (the fallback class is exactly what D7.7/v3 keeps rejected for
/// the degenerate geometry row, and the same honesty rule applies to caller-supplied vectors).
fn unit_direction(vector: [f64; 3], what: &str) -> Result<Vector3<f64>, String> {
    let v = Vector3::from(vector);
    if !v.iter().all(|component| component.is_finite()) {
        return Err(format!("{what} must be finite, got {vector:?}"));
    }
    if v.norm() <= MIN_DIRECTION_LENGTH {
        return Err(format!("{what} must be non-zero, got {vector:?}"));
    }
    Ok(v.normalize())
}

/// D7.7 (v3) classification of one analytic edge — the input to the frozen contract table.
///
/// `Degenerate` is checked first: a zero-length (or zero-tangent) edge has no direction *and* is
/// invalid geometry, so it must not be reported as a decided `false`. A valid closed curve has a zero
/// chord but non-zero length; that is `NonStraight`, not degenerate.
fn classify_edge(edge: &BRepEdge) -> Result<EdgeStraightness, String> {
    let finite = |point: [f64; 3]| point.iter().all(|component| component.is_finite());
    if !edge.length_mm.is_finite()
        || !finite(edge.start)
        || !finite(edge.end)
        || !finite(edge.midpoint)
        || !finite(edge.tangent)
    {
        return Err(format!(
            "EdgeParallel: edge {} has non-finite geometry, so neither its straightness nor its direction can be decided (contract D7.7/v3)",
            edge.edge_id
        ));
    }
    let tangent_length = Vector3::from(edge.tangent).norm();
    if edge.length_mm <= MIN_EDGE_LENGTH_MM || tangent_length <= MIN_DIRECTION_LENGTH {
        return Ok(EdgeStraightness::Degenerate);
    }

    let chord = Vector3::from(edge.end) - Vector3::from(edge.start);
    let chord_length = chord.norm();
    if chord_length <= MIN_EDGE_LENGTH_MM {
        // A valid closed curve (full circle / closed spline): no single direction, but valid.
        return Ok(EdgeStraightness::NonStraight);
    }
    let length_tol = STRAIGHT_REL_TOL * edge.length_mm.max(1.0);
    if (edge.length_mm - chord_length).abs() > length_tol {
        // An arc's length exceeds its chord; a line's length is its chord.
        return Ok(EdgeStraightness::NonStraight);
    }
    let chord_unit = chord / chord_length;
    let tangent_unit = Vector3::from(edge.tangent) / tangent_length;
    if tangent_unit.cross(&chord_unit).norm() > STRAIGHT_REL_TOL {
        return Ok(EdgeStraightness::NonStraight);
    }
    let chord_midpoint = (Vector3::from(edge.start) + Vector3::from(edge.end)) * 0.5;
    if (Vector3::from(edge.midpoint) - chord_midpoint).norm() > length_tol {
        // The stored midpoint of a line edge is the chord centre; an arc's midpoint is off the chord.
        return Ok(EdgeStraightness::NonStraight);
    }
    Ok(EdgeStraightness::Straight)
}

/// Undirected angle in degrees between an edge direction and an axis, reduced to `[0, 90]` the way
/// D7.7 compares edges (bidirectional, `170 deg == 10 deg`).
fn bidirectional_angle_deg(edge_tangent: [f64; 3], axis: Vector3<f64>) -> Result<f64, String> {
    let tangent = unit_direction(edge_tangent, "EdgeParallel: edge tangent")?;
    Ok(tangent.dot(&axis).abs().clamp(-1.0, 1.0).acos().to_degrees())
}

/// `EdgeParallel` through the frozen contract table (D7.7/v3): decide the edge class first, inspect
/// the angle only for a straight edge, and let the contract map the class to `Ok(bool)` / `Err`.
fn edge_parallel(edge: &BRepEdge, axis: [f64; 3], angle_tol_deg: f64) -> Result<bool, String> {
    let axis = unit_direction(axis, "EdgeParallel: axis")?;
    let straightness = classify_edge(edge)?;
    let angle = match straightness {
        EdgeStraightness::Straight => bidirectional_angle_deg(edge.tangent, axis)?,
        // A curved/degenerate edge has no single direction; the contract ignores the (meaningless)
        // angle for those classes and decides from the class alone.
        EdgeStraightness::NonStraight | EdgeStraightness::Degenerate => 0.0,
    };
    evaluate_edge_parallel(straightness, angle, angle_tol_deg)
        .map_err(|error| format!("EdgeParallel: edge {}: {error}", edge.edge_id))
}

fn eval_face_pred(solid: &BRepSolid, face: &BRepFace, pred: &SemanticPredicateContract) -> Result<bool, String> {
    match pred {
        SemanticPredicateContract::NormalParallel {
            dir,
            angle_tol_deg,
            bidirectional,
        } => {
            let direction = unit_direction(*dir, "NormalParallel: dir")?;
            if !angle_tol_deg.is_finite() || *angle_tol_deg < 0.0 {
                return Err(format!(
                    "NormalParallel: angle_tol_deg must be finite and >= 0, got {angle_tol_deg}"
                ));
            }
            // Contract D7 #4: the stored outward normal is the only normal the analytic backend has
            // (exact for planar faces). A degenerate normal is undecidable -> Err (D7.7/v3's
            // degenerate row); the v2 code's `unwrap_or(Vector3::z())` was a silent wrong answer.
            let normal = unit_direction(face.normal, "NormalParallel: face normal")?;
            let dot = normal.dot(&direction);
            let aligned = if *bidirectional { dot.abs() } else { dot };
            let ang = aligned.clamp(-1.0, 1.0).acos().to_degrees();
            Ok(ang <= *angle_tol_deg)
        }
        SemanticPredicateContract::AxisExtreme { .. } => Ok(true),
        SemanticPredicateContract::WithinSphere { center, radius_mm } => {
            let dist = (Vector3::from(face.centroid) - Vector3::from(*center)).norm();
            Ok(dist <= *radius_mm)
        }
        SemanticPredicateContract::SurfaceKind(tag) => {
            Ok(*tag == aether_contracts::SurfaceTypeTag::Any || face.surface.kind_tag() == *tag)
        }
        SemanticPredicateContract::FromFeature { feature_name } => Ok(face.provenance_feature == *feature_name),
        SemanticPredicateContract::AreaRange { min_mm2, max_mm2 } => {
            Ok(face.area_mm2 >= *min_mm2 && face.area_mm2 <= *max_mm2)
        }
        SemanticPredicateContract::AdjacentToFaces(sub) => {
            let target_faces: HashSet<u32> = evaluate_selector(solid, sub)?.into_iter().collect();
            if target_faces.contains(&face.face_id) {
                return Ok(true);
            }
            for e in &solid.edges {
                if e.adjacent_face_ids.contains(&face.face_id)
                    && e.adjacent_face_ids.iter().any(|id| target_faces.contains(id))
                {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        SemanticPredicateContract::And(list) => {
            for p in list {
                if !eval_face_pred(solid, face, p)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        SemanticPredicateContract::Or(list) => {
            for p in list {
                if eval_face_pred(solid, face, p)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        SemanticPredicateContract::Not(inner) => Ok(!eval_face_pred(solid, face, inner)?),
        SemanticPredicateContract::EdgeConvexity(_) | SemanticPredicateContract::EdgeParallel { .. } => Ok(false),
    }
}

fn eval_edge_pred(
    solid: &BRepSolid,
    face_map: &HashMap<u32, &BRepFace>,
    edge: &BRepEdge,
    pred: &SemanticPredicateContract,
) -> Result<bool, String> {
    match pred {
        SemanticPredicateContract::EdgeConvexity(tag) => {
            Ok(*tag == aether_contracts::EdgeConvexityTag::Any || edge.convexity == *tag)
        }
        SemanticPredicateContract::EdgeParallel { axis, angle_tol_deg } => edge_parallel(edge, *axis, *angle_tol_deg),
        SemanticPredicateContract::WithinSphere { center, radius_mm } => {
            let dist = (Vector3::from(edge.midpoint) - Vector3::from(*center)).norm();
            Ok(dist <= *radius_mm)
        }
        SemanticPredicateContract::FromFeature { feature_name } => Ok(edge
            .adjacent_face_ids
            .iter()
            .filter_map(|fid| face_map.get(fid))
            .any(|f| f.provenance_feature == *feature_name)),
        SemanticPredicateContract::AdjacentToFaces(sub) => {
            let target_faces: HashSet<u32> = evaluate_selector(solid, sub)?.into_iter().collect();
            Ok(edge.adjacent_face_ids.iter().any(|fid| target_faces.contains(fid)))
        }
        SemanticPredicateContract::AxisExtreme { .. } => Ok(true),
        SemanticPredicateContract::And(list) => {
            for p in list {
                if !eval_edge_pred(solid, face_map, edge, p)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        SemanticPredicateContract::Or(list) => {
            for p in list {
                if eval_edge_pred(solid, face_map, edge, p)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        SemanticPredicateContract::Not(inner) => Ok(!eval_edge_pred(solid, face_map, edge, inner)?),
        _ => Ok(false),
    }
}

fn eval_vertex_pred(pt: [f64; 3], pred: &SemanticPredicateContract) -> bool {
    match pred {
        SemanticPredicateContract::WithinSphere { center, radius_mm } => {
            (Vector3::from(pt) - Vector3::from(*center)).norm() <= *radius_mm
        }
        SemanticPredicateContract::And(list) => list.iter().all(|p| eval_vertex_pred(pt, p)),
        SemanticPredicateContract::Or(list) => list.iter().any(|p| eval_vertex_pred(pt, p)),
        SemanticPredicateContract::Not(inner) => !eval_vertex_pred(pt, inner),
        _ => true,
    }
}
