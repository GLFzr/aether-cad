use aether_contracts::{EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract, SurfaceTypeTag};
use aether_kernel::exact_brep::{ExactManifoldSolidBRep, ExactSurface3D};
use std::collections::{HashMap, HashSet};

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

    /// Build an AAG directly from an `ExactManifoldSolidBRep` parsed from a `.stp` file.
    pub fn from_exact_step_solid(solid: &ExactManifoldSolidBRep) -> Self {
        let mut face_contracts = Vec::new();
        let mut edge_to_faces: HashMap<u32, Vec<u32>> = HashMap::new();

        // Sorted key order: `solid.faces` is a `HashMap`, and an unsorted walk would make the
        // AAG (and therefore every downstream recognition result) hash-seed dependent.
        let mut face_ids: Vec<u32> = solid.faces.keys().copied().collect();
        face_ids.sort_unstable();
        for fid in face_ids {
            let face = &solid.faces[&fid];
            let (skind, normal, cyl_r) = match &face.surface {
                ExactSurface3D::Plane { placement } => (
                    SurfaceTypeTag::Plane,
                    [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
                    None,
                ),
                ExactSurface3D::Cylindrical { placement, radius } => (
                    SurfaceTypeTag::Cylinder,
                    [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
                    Some(*radius),
                ),
                ExactSurface3D::Conical { placement, .. } => (
                    SurfaceTypeTag::Cone,
                    [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
                    None,
                ),
                ExactSurface3D::Spherical { placement, .. } => (
                    SurfaceTypeTag::Sphere,
                    [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
                    None,
                ),
                ExactSurface3D::Toroidal { placement, .. } => (
                    SurfaceTypeTag::Torus,
                    [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
                    None,
                ),
                ExactSurface3D::BSplineSurfaceWithKnots { .. } => {
                    (SurfaceTypeTag::NurbsFreeform, [0.0, 0.0, 1.0], None)
                }
            };
            for lp in &face.bounds {
                for ce in &lp.coedges {
                    edge_to_faces.entry(ce.edge_id).or_default().push(fid);
                }
            }
            face_contracts.push(FaceMetadataContract {
                face_id: fid,
                surface_kind: skind,
                area_mm2: 100.0,
                centroid_mm: [0.0, 0.0, 0.0],
                normal,
                bbox_min_mm: [0.0, 0.0, 0.0],
                bbox_max_mm: [10.0, 10.0, 10.0],
                provenance_feature: face.provenance_feature.clone(),
                is_inner_cavity: !face.same_sense,
                cylinder_radius_mm: cyl_r,
            });
        }

        let mut edge_contracts = Vec::new();
        let mut edge_ids: Vec<u32> = solid.edges.keys().copied().collect();
        edge_ids.sort_unstable();
        for eid in edge_ids {
            let edge = &solid.edges[&eid];
            let adj = edge_to_faces.remove(&eid).unwrap_or_default();
            let (p0, d0) = edge.curve_3d.evaluate_d1(edge.t_start);
            let (p1, _) = edge.curve_3d.evaluate_d1(edge.t_end);
            edge_contracts.push(EdgeMetadataContract {
                edge_id: eid,
                length_mm: (p1 - p0).norm().max(1.0),
                midpoint_mm: [(p0.x + p1.x) * 0.5, (p0.y + p1.y) * 0.5, (p0.z + p1.z) * 0.5],
                tangent: [d0.x, d0.y, d0.z],
                dihedral_angle_deg: 270.0,
                convexity: EdgeConvexityTag::Convex,
                adjacent_face_ids: adj,
            });
        }

        Self::from_contracts(&face_contracts, &edge_contracts)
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
