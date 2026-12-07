//! Prismatic tetrahedral mesher (the only mesh-generation path of WP-I9).
//!
//! Pipeline (all steps are checks that can *fail closed*):
//!
//! 1. the surface must be a closed, outward-oriented 2-manifold ([`TriMesh::validate_closed_and_oriented`]);
//! 2. for each world axis, classify every triangle as a **cap** (planar, perpendicular to the axis,
//!    non-degenerate projection) or a **lateral** face (zero projection along the axis). The axis is
//!    accepted only when there are exactly two cap planes, every vertex lies on one of them, every
//!    lateral triangle has two vertices on one plane and one on the other, the two caps have the
//!    same cross-section area, that area matches `volume / axis_length`, and every lateral triangle
//!    projects onto a *boundary edge* of the cap triangulation (with exactly two lateral triangles
//!    per boundary edge);
//! 3. the cross-section triangulation is taken from the cap face itself, then uniformly
//!    red-refined `refinement_levels` times (area-preserving, conforming);
//! 4. layers are extruded along the axis and **every** triangular prism is split into eight
//!    tetrahedra through a per-prism centre node. (A three-tetrahedron prism split was considered
//!    and rejected: it is face-conforming only when each triangle can give one of its edges to the
//!    shared edge and every interior edge is claimed by exactly one neighbour — a matching
//!    condition that already fails by counting on this mesher's red-refined cross-sections at
//!    refinement level >= 2 (`T = 32 < E_interior = 40`), see `raw/prism_split_conformity.log`.
//!    The centre-node split keeps every boundary triangle identical between neighbours, so it
//!    conforms for *any* triangulation;)
//! 5. the resulting mesh is re-validated by [`TetMesh::from_raw`] and measured
//!    ([`PrismMeshReport`]): total volume against the surface volume, boundary-node distance to the
//!    input surface, interior nodes inside the solid, conformity and element quality.

use crate::axis::Axis;
use crate::error::{FeaError, FeaResult};
use crate::mesher::MeshOptions;
use crate::tet_mesh::{MeshQuality, TetMesh};
use crate::tri_mesh::{length, sub, TriMesh};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Measured report of one prismatic tetrahedralization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrismMeshReport {
    /// Extrusion axis the surface was decomposed along.
    pub axis: Axis,
    /// Axial coordinate of the first cap plane, in mm.
    pub axial_min_mm: f64,
    /// Axial coordinate of the second cap plane, in mm.
    pub axial_max_mm: f64,
    /// Distance between the cap planes, in mm.
    pub axis_length_mm: f64,
    /// Cap triangles in the input tessellation, per cap.
    pub cap_triangle_count_per_cap: usize,
    /// Lateral triangles in the input tessellation.
    pub lateral_triangle_count: usize,
    /// Cross-section triangles after red refinement.
    pub cross_section_triangle_count: usize,
    /// Cross-section nodes after red refinement.
    pub cross_section_node_count: usize,
    /// Cross-section area of the refined triangulation, in mm².
    pub cross_section_area_mm2: f64,
    /// Enclosed volume of the input surface mesh (the reference the tet mesh must match), in mm³.
    pub surface_volume_mm3: f64,
    /// Cross-section area implied by `surface_volume_mm3 / axis_length_mm`, in mm².
    pub implied_cross_section_area_mm2: f64,
    /// `|cross_section_area - implied_cross_section_area| / implied_cross_section_area` measured on
    /// the *input* cap tessellation (before red refinement).
    pub cap_area_relative_error: f64,
    /// The same relative area error re-measured after red refinement (must stay below 1e-9);
    /// it proves the refinement is area preserving.
    pub refined_area_relative_error: f64,
    /// Tetrahedra per prism in the split actually used (8: the conforming centre-node split).
    pub tets_per_prism: usize,
    /// Human-readable name of the prism split actually used.
    pub decomposition: String,
    /// Requested cross-section red-refinement levels.
    pub refinement_levels: u32,
    /// Requested number of layers along the axis.
    pub layers: u32,
    /// Total tetrahedral volume, in mm³.
    pub tet_mesh_volume_mm3: f64,
    /// `|tet_mesh_volume - surface_volume| / surface_volume`.
    pub volume_relative_error: f64,
    /// Max distance between a boundary node and the input surface, in mm.
    pub max_boundary_node_surface_distance_mm: f64,
    /// Number of nodes strictly inside the solid (not on a boundary face).
    pub interior_node_count: usize,
    /// Interior nodes whose winding number against the input surface is not 1 (must be 0).
    pub interior_nodes_outside_solid: usize,
    /// Measured mesh quality (conformity, element quality, boundary census, ...).
    pub quality: MeshQuality,
}

/// Maximum tetrahedra this mesher will build in one call; larger requests are an explicit error.
pub const MAX_TET_BUDGET: usize = 4_000_000;

/// Detected prism geometry before tetrahedralization.
struct PrismGeometry {
    axis: Axis,
    z0: f64,
    z1: f64,
    nodes2d: Vec<[f64; 2]>,
    tris2d: Vec<[u32; 3]>,
    cap_triangle_count: usize,
    lateral_triangle_count: usize,
    cross_section_area_mm2: f64,
    surface_volume_mm3: f64,
    implied_cross_section_area_mm2: f64,
    cross_section_area_relative_error: f64,
}

/// Generates a conforming linear tetrahedral mesh of a prismatic solid from its closed surface mesh.
///
/// See the module documentation for the accepted shape family and the report fields. Returns
/// [`FeaError::UnsupportedGeometry`] (naming every axis and the measured reason it was rejected)
/// when the surface is not a prismatic solid along any principal axis.
pub fn mesh_prismatic(surface: &TriMesh, options: &MeshOptions) -> FeaResult<(TetMesh, PrismMeshReport)> {
    if options.layers == 0 {
        return Err(FeaError::InvalidInput("layers must be >= 1".into()));
    }
    if !options.weld_tolerance_mm.is_finite() || options.weld_tolerance_mm <= 0.0 {
        return Err(FeaError::InvalidInput(format!(
            "weld tolerance must be finite and > 0 mm, got {}",
            options.weld_tolerance_mm
        )));
    }
    surface.validate_closed_and_oriented()?;
    let bbox = surface.bbox();
    let diagonal = length(sub(bbox[1], bbox[0]));
    if !diagonal.is_finite() || diagonal <= 0.0 {
        return Err(FeaError::InvalidInput(
            "the surface mesh has a degenerate (zero-size) bounding box".into(),
        ));
    }

    let mut rejected: Vec<String> = Vec::new();
    let mut best: Option<PrismGeometry> = None;
    for axis in Axis::all() {
        match detect_prism(surface, axis, diagonal) {
            Ok(geometry) => {
                let replace = match &best {
                    None => true,
                    Some(current) => (geometry.z1 - geometry.z0) > (current.z1 - current.z0),
                };
                if replace {
                    best = Some(geometry);
                }
            }
            Err(reason) => rejected.push(format!("{axis}: {reason}")),
        }
    }
    let geometry = best.ok_or_else(|| {
        FeaError::UnsupportedGeometry(format!(
            "the surface mesh is not a prismatic solid along any principal axis; per-axis diagnosis: {}",
            rejected.join(" | ")
        ))
    })?;

    // Cross-section refinement (area-preserving conforming 1-to-4 subdivision).
    let mut nodes2d = geometry.nodes2d.clone();
    let mut tris2d = geometry.tris2d.clone();
    for _ in 0..options.refinement_levels {
        refine_2d_once(&mut nodes2d, &mut tris2d);
        if tris2d.len() > 1_000_000 {
            return Err(FeaError::InvalidInput(format!(
                "cross-section refinement level {} would produce {} triangles; refusing to build an \
                 unreasonably large cross-section mesh",
                options.refinement_levels,
                tris2d.len()
            )));
        }
    }
    let refined_area: f64 = tris2d.iter().map(|t| tri_area2d(&nodes2d, t)).sum();
    let area_relative_error = ((refined_area - geometry.implied_cross_section_area_mm2).abs())
        / geometry.implied_cross_section_area_mm2.abs();
    if area_relative_error > 1.0e-9 {
        return Err(FeaError::DegenerateMesh(format!(
            "cross-section red refinement changed the enclosed area by {area_relative_error:.3e} \
             (before {:.6} mm², after {:.6} mm²); refinement must be area-preserving",
            geometry.cross_section_area_mm2, refined_area
        )));
    }

    // The prism split is always the conforming eight-tet centre-node split. A three-tet prism
    // split (the Kuhn-style 3-tet decomposition) is *not* face-conforming across a general prism
    // grid: its three lateral-rectangle diagonals are coupled asymmetrically, so two prisms that
    // share a lateral rectangle cannot both keep their boundary triangulation. The centre-node
    // split keeps every boundary triangle (caps and half-rectangles) identical between neighbours,
    // so conformity holds for any cross-section triangulation. This is recorded in the WP-I9
    // report and measured by `quality.is_conforming`.
    let tets_per_prism = 8usize;
    let estimated_tets = tris2d
        .len()
        .saturating_mul(options.layers as usize)
        .saturating_mul(tets_per_prism);
    if estimated_tets > MAX_TET_BUDGET {
        return Err(FeaError::InvalidInput(format!(
            "requested mesh would contain an estimated {estimated_tets} tetrahedra, above the \
             {MAX_TET_BUDGET} budget; reduce refinement_levels or layers"
        )));
    }

    let axis = geometry.axis;
    let n2d = nodes2d.len();
    let n_layers = options.layers as usize;
    let axial = |layer: usize| -> f64 {
        if n_layers == 0 {
            geometry.z0
        } else {
            geometry.z0 + (geometry.z1 - geometry.z0) * (layer as f64) / (n_layers as f64)
        }
    };

    let mut nodes: Vec<[f64; 3]> = Vec::with_capacity(n2d * (n_layers + 1) + tris2d.len() * n_layers);
    for layer in 0..=n_layers {
        let z = axial(layer);
        for uv in &nodes2d {
            nodes.push(axis.embed(z, *uv));
        }
    }
    let base = |layer: usize, v: u32| -> u32 { (layer * n2d) as u32 + v };
    let mut tets: Vec<[u32; 4]> = Vec::with_capacity(estimated_tets);
    {
        for layer in 0..n_layers {
            let lo = layer;
            let up = layer + 1;
            for tri in &tris2d {
                let (v0, v1, v2) = (tri[0], tri[1], tri[2]);
                let b = [base(lo, v0), base(lo, v1), base(lo, v2)];
                let t = [base(up, v0), base(up, v1), base(up, v2)];
                let centroid = [
                    (nodes[b[0] as usize][0]
                        + nodes[b[1] as usize][0]
                        + nodes[b[2] as usize][0]
                        + nodes[t[0] as usize][0]
                        + nodes[t[1] as usize][0]
                        + nodes[t[2] as usize][0])
                        / 6.0,
                    (nodes[b[0] as usize][1]
                        + nodes[b[1] as usize][1]
                        + nodes[b[2] as usize][1]
                        + nodes[t[0] as usize][1]
                        + nodes[t[1] as usize][1]
                        + nodes[t[2] as usize][1])
                        / 6.0,
                    (nodes[b[0] as usize][2]
                        + nodes[b[1] as usize][2]
                        + nodes[b[2] as usize][2]
                        + nodes[t[0] as usize][2]
                        + nodes[t[1] as usize][2]
                        + nodes[t[2] as usize][2])
                        / 6.0,
                ];
                let center = nodes.len() as u32;
                nodes.push(centroid);
                // Two cap triangles.
                tets.push([center, b[0], b[1], b[2]]);
                tets.push([center, t[0], t[1], t[2]]);
                // Three lateral rectangles, each split by a deterministic diagonal that both
                // neighbouring prisms compute identically (it depends only on the two shared
                // cross-section node ids).
                for (i, j) in [(v0, v1), (v1, v2), (v2, v0)] {
                    let bi = base(lo, i);
                    let bj = base(lo, j);
                    let ti = base(up, i);
                    let tj = base(up, j);
                    if i < j {
                        tets.push([center, bi, bj, tj]);
                        tets.push([center, bi, tj, ti]);
                    } else {
                        tets.push([center, bj, bi, ti]);
                        tets.push([center, bj, ti, tj]);
                    }
                }
            }
        }
    }

    let mesh = TetMesh::from_raw(nodes, tets)?;
    let quality = mesh.quality();
    let surface_volume = geometry.surface_volume_mm3;
    let tet_volume = quality.total_volume_mm3;
    let volume_relative_error = if surface_volume.abs() > 0.0 {
        (tet_volume - surface_volume).abs() / surface_volume.abs()
    } else {
        f64::INFINITY
    };

    let boundary_mask = mesh.boundary_node_mask();
    let mut interior_node_count = 0usize;
    let mut interior_nodes_outside_solid = 0usize;
    for (i, on_boundary) in boundary_mask.iter().enumerate() {
        if !on_boundary {
            interior_node_count += 1;
            if !surface.contains_point(mesh.nodes()[i]) {
                interior_nodes_outside_solid += 1;
            }
        }
    }
    let max_boundary_node_surface_distance_mm = mesh.max_boundary_node_surface_distance_mm(surface);

    let report = PrismMeshReport {
        axis,
        axial_min_mm: geometry.z0,
        axial_max_mm: geometry.z1,
        axis_length_mm: geometry.z1 - geometry.z0,
        cap_triangle_count_per_cap: geometry.cap_triangle_count,
        lateral_triangle_count: geometry.lateral_triangle_count,
        cross_section_triangle_count: tris2d.len(),
        cross_section_node_count: n2d,
        cross_section_area_mm2: refined_area,
        surface_volume_mm3: surface_volume,
        implied_cross_section_area_mm2: geometry.implied_cross_section_area_mm2,
        cap_area_relative_error: geometry.cross_section_area_relative_error,
        refined_area_relative_error: area_relative_error,
        tets_per_prism,
        decomposition: "eight_tet_centre_node".to_string(),
        refinement_levels: options.refinement_levels,
        layers: options.layers,
        tet_mesh_volume_mm3: tet_volume,
        volume_relative_error,
        max_boundary_node_surface_distance_mm,
        interior_node_count,
        interior_nodes_outside_solid,
        quality,
    };
    Ok((mesh, report))
}

/// Signed projection area (mm²) of triangle `t` onto the plane normal to `axis`.
fn projected_signed_area2d(surface: &TriMesh, t: &[u32; 3], axis: Axis) -> f64 {
    let p = surface.positions();
    let u0 = axis.uv(p[t[0] as usize]);
    let u1 = axis.uv(p[t[1] as usize]);
    let u2 = axis.uv(p[t[2] as usize]);
    cross2d([u1[0] - u0[0], u1[1] - u0[1]], [u2[0] - u0[0], u2[1] - u0[1]]) * 0.5
}

#[inline]
fn cross2d(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// Classifies the surface triangles for `axis` and extracts the cross-section triangulation.
fn detect_prism(surface: &TriMesh, axis: Axis, diagonal: f64) -> Result<PrismGeometry, String> {
    let coord_tol = 1.0e-7 * diagonal.max(1.0);
    let area_tol = 1.0e-12 * diagonal * diagonal + 1.0e-15;
    let a = axis.index();
    let positions = surface.positions();
    let triangles = surface.triangles();

    let mut cap_triangles: Vec<(usize, f64)> = Vec::new();
    let mut lateral_triangles: Vec<usize> = Vec::new();
    for (ti, t) in triangles.iter().enumerate() {
        let ax = [
            positions[t[0] as usize][a],
            positions[t[1] as usize][a],
            positions[t[2] as usize][a],
        ];
        let spread = ax[0].max(ax[1]).max(ax[2]) - ax[0].min(ax[1]).min(ax[2]);
        let proj_area = projected_signed_area2d(surface, t, axis).abs();
        if spread <= coord_tol && proj_area > area_tol {
            cap_triangles.push((ti, (ax[0] + ax[1] + ax[2]) / 3.0));
        } else if proj_area <= area_tol {
            lateral_triangles.push(ti);
        } else {
            return Err(format!(
                "triangle {ti} is neither a cap (not planar perpendicular to the axis) nor a lateral \
                 face (its projection along the axis has area {proj_area:.3e} mm² instead of 0), so the \
                 surface is not an extrusion along {axis}"
            ));
        }
    }
    if cap_triangles.is_empty() {
        return Err(format!(
            "no triangle is perpendicular to {axis}; there is no cap face along {axis}"
        ));
    }
    if lateral_triangles.is_empty() {
        return Err(format!(
            "no lateral face exists along {axis}; the body has no extrusion length"
        ));
    }

    // Cluster the cap planes: exactly two planes are required (a straight extrusion).
    let mut plane_values: Vec<f64> = cap_triangles.iter().map(|(_, v)| *v).collect();
    plane_values.sort_by(|l, r| l.partial_cmp(r).unwrap());
    let mut planes: Vec<f64> = Vec::new();
    for v in plane_values {
        match planes.last() {
            Some(last) if (v - *last).abs() <= coord_tol => {}
            _ => planes.push(v),
        }
    }
    if planes.len() != 2 {
        return Err(format!(
            "the cap triangles of the extrusion along {axis} lie on {} distinct planes ({}); a \
             straight extrusion has exactly two",
            planes.len(),
            planes.iter().map(|v| format!("{v:.6}")).collect::<Vec<_>>().join(", ")
        ));
    }
    let (z0, z1) = (planes[0], planes[1]);
    if !(z1 - z0).is_finite() || z1 - z0 <= 0.0 {
        return Err(format!("the two cap planes along {axis} coincide ({z0:.6} mm)"));
    }

    // Every vertex must lie on one of the two cap planes.
    for (vi, p) in positions.iter().enumerate() {
        let z = p[a];
        if (z - z0).abs() > coord_tol && (z - z1).abs() > coord_tol {
            return Err(format!(
                "vertex {vi} at axial coordinate {z:.6} mm lies between the cap planes {z0:.6} and \
                 {z1:.6}; the body is not a straight extrusion along {axis} (for example a tapered \
                 or revolved solid)"
            ));
        }
    }

    // Every lateral triangle must have two vertices on one plane and one on the other.
    for &ti in &lateral_triangles {
        let t = &triangles[ti];
        let mut on_z0 = 0;
        let mut on_z1 = 0;
        for &v in t {
            let z = positions[v as usize][a];
            if (z - z0).abs() <= coord_tol {
                on_z0 += 1;
            } else if (z - z1).abs() <= coord_tol {
                on_z1 += 1;
            }
        }
        if !((on_z0 == 2 && on_z1 == 1) || (on_z0 == 1 && on_z1 == 2)) {
            return Err(format!(
                "lateral triangle {ti} has vertices on the cap planes as z0 x {on_z0} / z1 x {on_z1} \
                 ({on_z0} + {on_z1} != 3); the surface is not a straight extrusion along {axis}"
            ));
        }
    }

    // Extract the cross-section triangulation from the upper cap (outward normal +axis).
    let mut upper_caps: Vec<usize> = Vec::new();
    let mut lower_caps: Vec<usize> = Vec::new();
    for (ti, plane) in &cap_triangles {
        if (plane - z1).abs() <= coord_tol {
            upper_caps.push(*ti);
        } else if (plane - z0).abs() <= coord_tol {
            lower_caps.push(*ti);
        } else {
            return Err(format!("cap triangle {ti} lies on neither cap plane along {axis}"));
        }
    }
    if upper_caps.is_empty() || lower_caps.is_empty() {
        return Err(format!(
            "the extrusion along {axis} has {} upper-cap and {} lower-cap triangles; both caps must \
             carry triangles",
            upper_caps.len(),
            lower_caps.len()
        ));
    }
    let upper_area = cap_projected_area(surface, axis, z1, &upper_caps, coord_tol, area_tol)?;
    let lower_area = cap_projected_area(surface, axis, z0, &lower_caps, coord_tol, area_tol)?;
    let cap_area_relative_difference = (upper_area - lower_area).abs() / upper_area.abs().max(1.0e-30);
    if cap_area_relative_difference > 1.0e-6 {
        return Err(format!(
            "the two caps along {axis} have different cross-section areas ({upper_area:.6} mm² vs \
             {lower_area:.6} mm², relative difference {cap_area_relative_difference:.3e}); the body is \
             not a straight extrusion (for example a cone frustum)"
        ));
    }

    // Cross-section area must equal volume / length (this is what makes the volume conserved).
    let surface_volume = surface.signed_volume_mm3();
    let axis_length = z1 - z0;
    let implied_area = surface_volume / axis_length;
    let area_relative_error = (upper_area - implied_area).abs() / implied_area.abs().max(1.0e-30);
    if !implied_area.is_finite() || implied_area <= 0.0 || area_relative_error > 1.0e-6 {
        return Err(format!(
            "the cap cross-section area along {axis} ({upper_area:.6} mm²) does not match the enclosed \
             volume / length ({implied_area:.6} mm², relative difference {area_relative_error:.3e}); \
             the body is not a straight extrusion"
        ));
    }

    // Build the 2-D cross-section: weld the projected cap corners, then validate the triangulation.
    let (nodes2d, tris2d) = extract_cap_2d(surface, axis, &upper_caps, coord_tol, area_tol)?;
    validate_cross_section_triangulation(&nodes2d, &tris2d, coord_tol)?;
    validate_lateral_faces(surface, axis, &lateral_triangles, &nodes2d, &tris2d, coord_tol)?;

    Ok(PrismGeometry {
        axis,
        z0,
        z1,
        nodes2d,
        tris2d,
        cap_triangle_count: upper_caps.len(),
        lateral_triangle_count: lateral_triangles.len(),
        cross_section_area_mm2: upper_area,
        surface_volume_mm3: surface_volume,
        implied_cross_section_area_mm2: implied_area,
        cross_section_area_relative_error: area_relative_error,
    })
}

/// Projects one cap's triangles and returns their total area, rejecting inconsistent winding.
fn cap_projected_area(
    surface: &TriMesh,
    axis: Axis,
    plane: f64,
    cap_triangles: &[usize],
    coord_tol: f64,
    area_tol: f64,
) -> Result<f64, String> {
    let a = axis.index();
    let positions = surface.positions();
    let triangles = surface.triangles();
    let mut positive = 0usize;
    let mut negative = 0usize;
    let mut area = 0.0;
    for &ti in cap_triangles {
        let t = &triangles[ti];
        for &v in t {
            if (positions[v as usize][a] - plane).abs() > coord_tol {
                return Err(format!(
                    "cap triangle {ti} has a vertex off the {plane:.6} mm cap plane"
                ));
            }
        }
        let proj = projected_signed_area2d(surface, t, axis);
        if proj > area_tol {
            positive += 1;
        } else if proj < -area_tol {
            negative += 1;
        } else {
            return Err(format!(
                "cap triangle {ti} projects to a zero-area triangle along {axis}"
            ));
        }
        area += proj.abs();
    }
    if positive > 0 && negative > 0 {
        return Err(format!(
            "the cap triangulation at {plane:.6} mm has {positive} positively and {negative} negatively \
             wound triangles; inconsistent winding makes the cross-section ambiguous"
        ));
    }
    Ok(area)
}

/// Extracts the upper cap triangulation as a 2-D indexed mesh (CCW winding in the `(u, v)` plane).
fn extract_cap_2d(
    surface: &TriMesh,
    axis: Axis,
    cap_triangles: &[usize],
    coord_tol: f64,
    area_tol: f64,
) -> Result<(Vec<[f64; 2]>, Vec<[u32; 3]>), String> {
    let positions = surface.positions();
    let triangles = surface.triangles();
    // Weld the projected cap corners with the same tolerance used for the prism classification.
    let inv = 1.0 / coord_tol;
    let mut lookup: HashMap<(i64, i64), u32> = HashMap::new();
    let mut nodes2d: Vec<[f64; 2]> = Vec::new();
    let mut welled: HashMap<u32, u32> = HashMap::new();
    let mut map_vertex = |vi: u32, nodes2d: &mut Vec<[f64; 2]>, lookup: &mut HashMap<(i64, i64), u32>| -> u32 {
        if let Some(id) = welled.get(&vi) {
            return *id;
        }
        let uv = axis.uv(positions[vi as usize]);
        let key = ((uv[0] * inv).round() as i64, (uv[1] * inv).round() as i64);
        let id = match lookup.get(&key) {
            Some(id) => *id,
            None => {
                let id = nodes2d.len() as u32;
                nodes2d.push(uv);
                lookup.insert(key, id);
                id
            }
        };
        welled.insert(vi, id);
        id
    };
    let mut tris2d: Vec<[u32; 3]> = Vec::with_capacity(cap_triangles.len());
    let mut positive = 0usize;
    let mut negative = 0usize;
    for &ti in cap_triangles {
        let t = &triangles[ti];
        let i0 = map_vertex(t[0], &mut nodes2d, &mut lookup);
        let i1 = map_vertex(t[1], &mut nodes2d, &mut lookup);
        let i2 = map_vertex(t[2], &mut nodes2d, &mut lookup);
        if i0 == i1 || i1 == i2 || i0 == i2 {
            return Err(format!(
                "cap triangle {ti} collapses after welding its projected corners at {coord_tol:e} mm; \
                 the cap tessellation is degenerate"
            ));
        }
        let uv0 = nodes2d[i0 as usize];
        let uv1 = nodes2d[i1 as usize];
        let uv2 = nodes2d[i2 as usize];
        let signed = cross2d([uv1[0] - uv0[0], uv1[1] - uv0[1]], [uv2[0] - uv0[0], uv2[1] - uv0[1]]) * 0.5;
        if signed > area_tol {
            positive += 1;
            tris2d.push([i0, i1, i2]);
        } else if signed < -area_tol {
            negative += 1;
            tris2d.push([i0, i2, i1]);
        } else {
            return Err(format!(
                "cap triangle {ti} has zero projected area; the cap tessellation is degenerate"
            ));
        }
    }
    if positive > 0 && negative > 0 {
        return Err(format!(
            "the upper cap tessellation mixes {positive} positively and {negative} negatively wound \
             triangles; the cap is not a consistently oriented triangulation"
        ));
    }
    Ok((nodes2d, tris2d))
}

/// Validates the 2-D cross-section triangulation (edge census, closed boundary loops, positive area).
fn validate_cross_section_triangulation(
    nodes2d: &[[f64; 2]],
    tris2d: &[[u32; 3]],
    coord_tol: f64,
) -> Result<(), String> {
    if tris2d.is_empty() {
        return Err("the cap triangulation is empty".into());
    }
    let mut edge_count: HashMap<(u32, u32), u32> = HashMap::new();
    for t in tris2d {
        for k in 0..3 {
            let a = t[k];
            let b = t[(k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            *edge_count.entry(key).or_insert(0) += 1;
        }
    }
    let mut boundary_degree: HashMap<u32, u32> = HashMap::new();
    let mut boundary_edges = 0usize;
    for ((a, b), count) in &edge_count {
        if *count > 2 {
            return Err(format!(
                "cross-section edge ({a}, {b}) is used by {count} triangles; the cap tessellation is \
                 non-manifold"
            ));
        }
        if *count == 1 {
            boundary_edges += 1;
            *boundary_degree.entry(*a).or_insert(0) += 1;
            *boundary_degree.entry(*b).or_insert(0) += 1;
        }
    }
    if boundary_edges < 3 {
        return Err(format!(
            "the cross-section has {boundary_edges} boundary edges; it does not form a polygon"
        ));
    }
    if let Some((node, degree)) = boundary_degree.iter().find(|(_, d)| **d != 2) {
        return Err(format!(
            "cross-section boundary is not a set of simple closed loops: node {node} has boundary \
             degree {degree} (a loop vertex must have exactly 2 boundary edges), near tolerance \
             {coord_tol:e} mm"
        ));
    }
    let area: f64 = tris2d.iter().map(|t| tri_area2d(nodes2d, t)).sum();
    if !area.is_finite() || area <= 0.0 {
        return Err(format!(
            "the cross-section triangulation has non-positive area ({area:.6} mm²)"
        ));
    }
    Ok(())
}

/// Checks that every lateral triangle projects onto a cross-section boundary edge and that each
/// boundary edge carries exactly two lateral triangles (a closed prism side wall).
fn validate_lateral_faces(
    surface: &TriMesh,
    axis: Axis,
    lateral_triangles: &[usize],
    nodes2d: &[[f64; 2]],
    tris2d: &[[u32; 3]],
    coord_tol: f64,
) -> Result<(), String> {
    let positions = surface.positions();
    let triangles = surface.triangles();
    // Vertex → cross-section node id, by projected coordinate.
    let inv = 1.0 / coord_tol;
    let mut lookup: HashMap<(i64, i64), u32> = HashMap::new();
    for (i, uv) in nodes2d.iter().enumerate() {
        lookup.insert(((uv[0] * inv).round() as i64, (uv[1] * inv).round() as i64), i as u32);
    }
    // Boundary edge set of the cross-section.
    let mut edge_count: HashMap<(u32, u32), u32> = HashMap::new();
    for t in tris2d {
        for k in 0..3 {
            let a = t[k];
            let b = t[(k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            *edge_count.entry(key).or_insert(0) += 1;
        }
    }
    let boundary_edges: Vec<(u32, u32)> = edge_count.iter().filter(|(_, c)| **c == 1).map(|(e, _)| *e).collect();
    let mut usage: HashMap<(u32, u32), u32> = HashMap::new();
    for &ti in lateral_triangles {
        let t = &triangles[ti];
        let mut ids: Vec<u32> = Vec::with_capacity(3);
        for &v in t {
            let uv = axis.uv(positions[v as usize]);
            let key = ((uv[0] * inv).round() as i64, (uv[1] * inv).round() as i64);
            match lookup.get(&key) {
                Some(id) => {
                    if !ids.contains(id) {
                        ids.push(*id);
                    }
                }
                None => {
                    return Err(format!(
                        "lateral triangle {ti} has a projected corner at ({:.6}, {:.6}) that is not a \
                         cross-section node; the side wall does not connect to the caps",
                        uv[0], uv[1]
                    ))
                }
            }
        }
        if ids.len() != 2 {
            return Err(format!(
                "lateral triangle {ti} projects onto {} distinct cross-section nodes instead of the 2 \
                 of a prism side face along {axis}",
                ids.len()
            ));
        }
        let key = if ids[0] < ids[1] {
            (ids[0], ids[1])
        } else {
            (ids[1], ids[0])
        };
        if !edge_count.contains_key(&key) {
            return Err(format!(
                "lateral triangle {ti} projects onto cross-section nodes ({}, {}) which do not form a \
                 triangle edge; the side wall does not correspond to the cap boundary",
                key.0, key.1
            ));
        }
        if edge_count.get(&key).copied().unwrap_or(0) != 1 {
            return Err(format!(
                "lateral triangle {ti} projects onto interior cross-section edge ({}, {}); a prism \
                 side face must lie on the cross-section boundary",
                key.0, key.1
            ));
        }
        *usage.entry(key).or_insert(0) += 1;
    }
    for e in &boundary_edges {
        let count = usage.get(e).copied().unwrap_or(0);
        if count != 2 {
            return Err(format!(
                "cross-section boundary edge ({}, {}) is used by {count} lateral triangles; a closed \
                 prism side wall has exactly 2",
                e.0, e.1
            ));
        }
    }
    if usage.len() != boundary_edges.len() {
        return Err(format!(
            "{} cross-section boundary edges are covered by lateral triangles but the cap has {}; the \
             side wall and cap tessellation disagree",
            usage.len(),
            boundary_edges.len()
        ));
    }
    Ok(())
}

/// One uniform red refinement: every triangle is split into four by its edge midpoints.
fn refine_2d_once(nodes2d: &mut Vec<[f64; 2]>, tris2d: &mut Vec<[u32; 3]>) {
    let mut midpoint: HashMap<(u32, u32), u32> = HashMap::with_capacity(tris2d.len() * 2);
    let mut local_nodes = std::mem::take(nodes2d);
    let mut refined: Vec<[u32; 3]> = Vec::with_capacity(tris2d.len() * 4);
    for tri in tris2d.iter() {
        let a = tri[0];
        let b = tri[1];
        let c = tri[2];
        let m_ab = midpoint_id(&mut local_nodes, &mut midpoint, a, b);
        let m_bc = midpoint_id(&mut local_nodes, &mut midpoint, b, c);
        let m_ca = midpoint_id(&mut local_nodes, &mut midpoint, c, a);
        refined.push([a, m_ab, m_ca]);
        refined.push([m_ab, b, m_bc]);
        refined.push([m_ca, m_bc, c]);
        refined.push([m_ab, m_bc, m_ca]);
    }
    *nodes2d = local_nodes;
    *tris2d = refined;
}

fn midpoint_id(nodes: &mut Vec<[f64; 2]>, cache: &mut HashMap<(u32, u32), u32>, a: u32, b: u32) -> u32 {
    let key = if a < b { (a, b) } else { (b, a) };
    if let Some(id) = cache.get(&key) {
        return *id;
    }
    let pa = nodes[a as usize];
    let pb = nodes[b as usize];
    let id = nodes.len() as u32;
    nodes.push([(pa[0] + pb[0]) * 0.5, (pa[1] + pb[1]) * 0.5]);
    cache.insert(key, id);
    id
}

fn tri_area2d(nodes: &[[f64; 2]], t: &[u32; 3]) -> f64 {
    let a = nodes[t[0] as usize];
    let b = nodes[t[1] as usize];
    let c = nodes[t[2] as usize];
    cross2d([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]).abs() * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tri_mesh::TriMesh;

    /// Outward-oriented closed rectangular box surface mesh, axis-aligned, sharing 8 corners.
    fn box_surface(dx: f64, dy: f64, dz: f64) -> TriMesh {
        let corners = [
            [0.0, 0.0, 0.0],
            [dx, 0.0, 0.0],
            [dx, dy, 0.0],
            [0.0, dy, 0.0],
            [0.0, 0.0, dz],
            [dx, 0.0, dz],
            [dx, dy, dz],
            [0.0, dy, dz],
        ];
        let quads: [[u32; 4]; 6] = [
            [0, 3, 2, 1], // -z (outward -z)
            [4, 5, 6, 7], // +z
            [0, 1, 5, 4], // -y
            [1, 2, 6, 5], // +x
            [2, 3, 7, 6], // +y
            [3, 0, 4, 7], // -x
        ];
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        for q in quads {
            triangles.push([q[0], q[1], q[2]]);
            triangles.push([q[0], q[2], q[3]]);
        }
        TriMesh::from_raw(corners.to_vec(), triangles).unwrap()
    }

    /// Faceted regular polygon prism (a "cylinder tessellation") along +Z.
    fn polygon_prism_surface(radius: f64, height: f64, sides: usize) -> TriMesh {
        let mut positions = Vec::new();
        let mut triangles = Vec::new();
        for k in 0..sides {
            let angle = 2.0 * std::f64::consts::PI * (k as f64) / (sides as f64);
            positions.push([radius * angle.cos(), radius * angle.sin(), 0.0]);
        }
        for k in 0..sides {
            let angle = 2.0 * std::f64::consts::PI * (k as f64) / (sides as f64);
            positions.push([radius * angle.cos(), radius * angle.sin(), height]);
        }
        let bottom_center = positions.len() as u32;
        positions.push([0.0, 0.0, 0.0]);
        let top_center = positions.len() as u32;
        positions.push([0.0, 0.0, height]);
        for k in 0..sides {
            let next = (k + 1) % sides;
            // side quad, outward oriented
            let b0 = k as u32;
            let b1 = next as u32;
            let t0 = (sides + k) as u32;
            let t1 = (sides + next) as u32;
            triangles.push([b0, b1, t1]);
            triangles.push([b0, t1, t0]);
            // bottom cap (outward -z): fan in reverse order
            triangles.push([bottom_center, b1, b0]);
            // top cap (outward +z)
            triangles.push([top_center, t0, t1]);
        }
        TriMesh::from_raw(positions, triangles).unwrap()
    }

    #[test]
    fn box_mesh_conserves_volume_and_is_conforming() {
        let surface = box_surface(100.0, 10.0, 10.0);
        let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(1, 24)).unwrap();
        assert_eq!(report.axis, Axis::X);
        assert!((report.axis_length_mm - 100.0).abs() < 1.0e-12);
        assert_eq!(report.tets_per_prism, 8);
        assert_eq!(report.decomposition, "eight_tet_centre_node");
        assert!((report.cross_section_area_mm2 - 100.0).abs() < 1.0e-9);
        assert!(report.volume_relative_error < 1.0e-12, "{report:?}");
        assert_eq!(report.quality.negative_tet_count, 0);
        assert_eq!(report.quality.zero_tet_count, 0);
        assert!(report.quality.is_conforming, "{report:?}");
        assert!(report.max_boundary_node_surface_distance_mm < 1.0e-9);
        assert_eq!(report.interior_nodes_outside_solid, 0);
        assert!(report.quality.min_normalized_quality > 0.05, "{:?}", report.quality);
        assert!(report.quality.min_dihedral_angle_deg > 2.0, "{:?}", report.quality);
        // 8 cap triangles after one red refinement x 24 layers x 8 tets.
        assert_eq!(mesh.tet_count(), 8 * 24 * 8);
        assert!((mesh.total_volume_mm3() - 100.0 * 100.0).abs() < 1.0e-8);
    }

    #[test]
    fn faceted_polygon_prism_is_accepted_as_a_prism_tessellation() {
        let surface = polygon_prism_surface(20.0, 50.0, 32);
        let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(1, 3)).unwrap();
        assert_eq!(report.axis, Axis::Z);
        assert!(report.volume_relative_error < 1.0e-12);
        assert!(report.quality.is_conforming);
        assert!(report.max_boundary_node_surface_distance_mm < 1.0e-9);
        // The tessellation's volume, not the analytic pi*r^2*h, is the reference.
        let polygon_area = 0.5 * 32.0 * 20.0 * 20.0 * (2.0 * std::f64::consts::PI / 32.0).sin();
        assert!(
            (mesh.total_volume_mm3() - polygon_area * 50.0).abs() < 1.0e-8,
            "{}",
            mesh.total_volume_mm3()
        );
    }

    #[test]
    fn tapered_and_spherical_surfaces_are_explicitly_refused() {
        // A cone frustum: caps of different area.
        let positions = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
            [5.0, 0.0, 10.0],
            [0.0, 5.0, 10.0],
        ];
        let triangles = vec![
            [0, 2, 1],
            [3, 4, 5],
            [0, 1, 4],
            [0, 4, 3],
            [1, 2, 5],
            [1, 5, 4],
            [2, 0, 3],
            [2, 3, 5],
        ];
        let tapered = TriMesh::from_raw(positions, triangles).unwrap();
        let err = mesh_prismatic(&tapered, &MeshOptions::new(0, 1)).unwrap_err();
        assert!(matches!(err, FeaError::UnsupportedGeometry(_)), "{err:?}");
        assert!(err.to_string().contains("not a prismatic solid"), "{err}");

        // A crude octahedron (a sphere analogue): no cap plane decomposition at all.
        let positions = vec![
            [10.0, 0.0, 0.0],
            [-10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, -10.0, 0.0],
            [0.0, 0.0, 10.0],
            [0.0, 0.0, -10.0],
        ];
        let faces = vec![
            [0, 2, 4],
            [2, 1, 4],
            [1, 3, 4],
            [3, 0, 4],
            [2, 0, 5],
            [1, 2, 5],
            [3, 1, 5],
            [0, 3, 5],
        ];
        let octa = TriMesh::from_raw(positions, faces).unwrap();
        let err = mesh_prismatic(&octa, &MeshOptions::new(0, 1)).unwrap_err();
        assert!(matches!(err, FeaError::UnsupportedGeometry(_)));
        assert!(err.to_string().contains("per-axis diagnosis"), "{err}");
    }

    #[test]
    fn red_refinement_preserves_cross_section_area() {
        let mut nodes = vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
        let mut tris = vec![[0, 1, 2]];
        let area0: f64 = tris.iter().map(|t| tri_area2d(&nodes, t)).sum();
        for _ in 0..4 {
            refine_2d_once(&mut nodes, &mut tris);
        }
        let area1: f64 = tris.iter().map(|t| tri_area2d(&nodes, t)).sum();
        assert!((area0 - area1).abs() < 1.0e-12, "{area0} vs {area1}");
        assert_eq!(tris.len(), 256);
        for t in tris.iter() {
            let a = nodes[t[0] as usize];
            let b = nodes[t[1] as usize];
            let c = nodes[t[2] as usize];
            let signed = cross2d([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
            assert!(signed > 0.0, "red refinement must preserve CCW winding");
        }
    }

    #[test]
    fn budget_and_option_errors_are_explicit() {
        let surface = box_surface(100.0, 10.0, 10.0);
        let err = mesh_prismatic(&surface, &MeshOptions::new(0, 0)).unwrap_err();
        assert!(matches!(err, FeaError::InvalidInput(_)));
        let err = mesh_prismatic(&surface, &MeshOptions::new(0, 1).with_weld_tolerance_mm(0.0)).unwrap_err();
        assert!(matches!(err, FeaError::InvalidInput(_)));
        // 2 * 4^9 cap triangles x 1 layer x 3 tets is over the budget.
        let err = mesh_prismatic(&surface, &MeshOptions::new(12, 1)).unwrap_err();
        assert!(matches!(err, FeaError::InvalidInput(_)), "{err:?}");
        assert!(
            err.to_string().contains("budget") || err.to_string().contains("refinement"),
            "{err}"
        );
    }
}
