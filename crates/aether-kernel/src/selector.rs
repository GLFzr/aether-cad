use aether_contracts::{
    SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use nalgebra::Vector3;
use std::collections::{HashMap, HashSet};

use crate::brep::{BRepEdge, BRepFace, BRepSolid};

/// Zero-TNP spatial semantic selector evaluator.
/// Dynamically evaluates spatial vectors, convexity, surface types, and provenance tags
/// with zero reliance on brittle array indices.
pub fn evaluate_selector(
    solid: &BRepSolid,
    selector: &SemanticSelectorContract,
) -> Result<Vec<u32>, String> {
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
            let face_map: HashMap<u32, &BRepFace> =
                solid.faces.iter().map(|f| (f.face_id, f)).collect();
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

fn eval_face_pred(
    solid: &BRepSolid,
    face: &BRepFace,
    pred: &SemanticPredicateContract,
) -> Result<bool, String> {
    match pred {
        SemanticPredicateContract::NormalParallel {
            dir,
            angle_tol_deg,
            bidirectional,
        } => {
            let d = Vector3::from(*dir).try_normalize(1e-12).unwrap_or(Vector3::z());
            let n = Vector3::from(face.normal).try_normalize(1e-12).unwrap_or(Vector3::z());
            let dot = n.dot(&d);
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
        SemanticPredicateContract::FromFeature { feature_name } => {
            Ok(face.provenance_feature == *feature_name)
        }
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
        SemanticPredicateContract::EdgeConvexity(_) | SemanticPredicateContract::EdgeParallel { .. } => {
            Ok(false)
        }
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
        SemanticPredicateContract::EdgeParallel { axis, angle_tol_deg } => {
            let ax = Vector3::from(*axis).try_normalize(1e-12).unwrap_or(Vector3::z());
            let t = Vector3::from(edge.tangent).try_normalize(1e-12).unwrap_or(Vector3::x());
            let ang = t.dot(&ax).abs().clamp(-1.0, 1.0).acos().to_degrees();
            Ok(ang <= *angle_tol_deg)
        }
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
            Ok(edge
                .adjacent_face_ids
                .iter()
                .any(|fid| target_faces.contains(fid)))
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
