//! T13a acceptance evidence: real B-Rep mesh SDF + shared-vertex Surface Nets extraction.
//!
//! These tests are the evidence for replacing the legacy voxel-wall quads
//! (`generate_lattice_infill_mesh_voxel_legacy`) with dual-contouring-style surface nets driven
//! by a genuine signed distance to the envelope triangle mesh.

use std::time::Instant;

use aether_contracts::TessellatedSolidContract;
use aether_kernel::brep::{make_box_brep, make_cylinder_brep, AnalyticalSurface, BRepFace, BRepSolid};
use aether_kernel::sdf::{
    eval_analytic_sdf, eval_brep_box_sdf, eval_brep_mesh_sdf, eval_brep_mesh_sdf_brute_force, eval_tpms_sdf,
    generate_lattice_infill_mesh, generate_lattice_infill_mesh_voxel_legacy, triangle_mesh_manifold_stats, AnalyticSdf,
    BrepMeshDistanceIndex, LatticeKind,
};
use nalgebra::Vector3;

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn triangle_count(mesh: &TessellatedSolidContract) -> usize {
    mesh.indices.len() / 3
}

fn vertex_count(mesh: &TessellatedSolidContract) -> usize {
    mesh.positions.len() / 3
}

fn mesh_vertex(mesh: &TessellatedSolidContract, index: usize) -> Vector3<f64> {
    Vector3::new(
        mesh.positions[index * 3] as f64,
        mesh.positions[index * 3 + 1] as f64,
        mesh.positions[index * 3 + 2] as f64,
    )
}

fn mesh_triangle(mesh: &TessellatedSolidContract, triangle: usize) -> [Vector3<f64>; 3] {
    let base = triangle * 3;
    [
        mesh_vertex(mesh, mesh.indices[base] as usize),
        mesh_vertex(mesh, mesh.indices[base + 1] as usize),
        mesh_vertex(mesh, mesh.indices[base + 2] as usize),
    ]
}

fn unit_triangle_normals(mesh: &TessellatedSolidContract) -> Vec<Vector3<f64>> {
    (0..triangle_count(mesh))
        .map(|t| {
            let [a, b, c] = mesh_triangle(mesh, t);
            (b - a)
                .cross(&(c - a))
                .try_normalize(1e-12)
                .unwrap_or_else(Vector3::zeros)
        })
        .collect()
}

fn axis_aligned_fraction(normals: &[Vector3<f64>]) -> f64 {
    if normals.is_empty() {
        return 0.0;
    }
    let count = normals
        .iter()
        .filter(|n| n.x.abs().max(n.y.abs()).max(n.z.abs()) >= 1.0 - 1e-6)
        .count();
    count as f64 / normals.len() as f64
}

fn all_components_nonzero_fraction(normals: &[Vector3<f64>], threshold: f64) -> f64 {
    if normals.is_empty() {
        return 0.0;
    }
    let count = normals
        .iter()
        .filter(|n| n.x.abs() >= threshold && n.y.abs() >= threshold && n.z.abs() >= threshold)
        .count();
    count as f64 / normals.len() as f64
}

fn max_abs_component(normals: &[Vector3<f64>]) -> f64 {
    normals
        .iter()
        .map(|n| n.x.abs().max(n.y.abs()).max(n.z.abs()))
        .fold(0.0f64, f64::max)
}

fn mesh_signed_volume(mesh: &TessellatedSolidContract) -> f64 {
    let mut volume6 = 0.0f64;
    for t in 0..triangle_count(mesh) {
        let [a, b, c] = mesh_triangle(mesh, t);
        volume6 += a.dot(&b.cross(&c));
    }
    volume6 / 6.0
}

/// Mean `|sdf|` at triangle centroids: a staircase/aliasing error metric.
fn mean_abs_sdf_at_triangle_centroids(mesh: &TessellatedSolidContract, field: &dyn Fn(Vector3<f64>) -> f64) -> f64 {
    let mut sum = 0.0;
    for t in 0..triangle_count(mesh) {
        let [a, b, c] = mesh_triangle(mesh, t);
        sum += field((a + b + c) / 3.0).abs();
    }
    sum / triangle_count(mesh).max(1) as f64
}

/// Agreement between geometric triangle normals and the stored (SDF-gradient) vertex normals.
///
/// Returns `(unweighted_fraction, area_weighted_fraction)`. The area-weighted value is the
/// meaningful one: f32 sliver triangles can have numerically noisy geometric normals.
fn orientation_agreement(mesh: &TessellatedSolidContract) -> (f64, f64) {
    let mut agree = 0usize;
    let mut total = 0usize;
    let mut area_total = 0.0f64;
    let mut area_agree = 0.0f64;
    for t in 0..triangle_count(mesh) {
        let [a, b, c] = mesh_triangle(mesh, t);
        let geometric = (b - a).cross(&(c - a));
        let area = 0.5 * geometric.norm();
        total += 1;
        area_total += area;
        let base = t * 3;
        let mut stored = Vector3::zeros();
        for corner in 0..3 {
            let v = mesh.indices[base + corner] as usize;
            stored += Vector3::new(
                mesh.normals[v * 3] as f64,
                mesh.normals[v * 3 + 1] as f64,
                mesh.normals[v * 3 + 2] as f64,
            );
        }
        if stored.norm() > 1e-12 && geometric.dot(&stored) > 0.0 {
            agree += 1;
            area_agree += area;
        }
    }
    (agree as f64 / total.max(1) as f64, area_agree / area_total.max(1e-12))
}

/// Deterministic uniform sample in `[0, 1)` from a 64-bit LCG.
fn lcg_next(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 11) as f64) / ((1u64 << 53) as f64)
}

fn random_points(bmin: Vector3<f64>, bmax: Vector3<f64>, count: usize, seed: u64) -> Vec<Vector3<f64>> {
    let mut state = seed;
    let extent = bmax - bmin;
    (0..count)
        .map(|_| {
            Vector3::new(
                bmin.x + extent.x * lcg_next(&mut state),
                bmin.y + extent.y * lcg_next(&mut state),
                bmin.z + extent.z * lcg_next(&mut state),
            )
        })
        .collect()
}

/// UV sphere B-Rep solid (shared vertices, consistently outward-wound triangles).
fn make_uv_sphere_brep(center: [f64; 3], radius: f64, segments: usize, rings: usize) -> BRepSolid {
    assert!(segments >= 8 && rings >= 4);
    let c = Vector3::from(center);
    let mut vertices: Vec<[f64; 3]> = Vec::with_capacity((rings - 1) * segments + 2);
    vertices.push([c.x, c.y, c.z + radius]);
    for ring in 1..rings {
        let theta = std::f64::consts::PI * ring as f64 / rings as f64;
        let z = radius * theta.cos();
        let r = radius * theta.sin();
        for segment in 0..segments {
            let phi = std::f64::consts::TAU * segment as f64 / segments as f64;
            vertices.push([c.x + r * phi.cos(), c.y + r * phi.sin(), c.z + z]);
        }
    }
    vertices.push([c.x, c.y, c.z - radius]);
    let north = 0usize;
    let south = vertices.len() - 1;
    let ring_vertex = |ring: usize, segment: usize| -> usize { 1 + (ring - 1) * segments + segment % segments };

    let mut triangles: Vec<[usize; 3]> = Vec::with_capacity(segments * 2 * rings);
    for segment in 0..segments {
        let a = ring_vertex(1, segment);
        let b = ring_vertex(1, segment + 1);
        triangles.push([north, a, b]);
    }
    for ring in 1..rings - 1 {
        for segment in 0..segments {
            let u0 = ring_vertex(ring, segment);
            let u1 = ring_vertex(ring, segment + 1);
            let l0 = ring_vertex(ring + 1, segment);
            let l1 = ring_vertex(ring + 1, segment + 1);
            triangles.push([u0, l0, l1]);
            triangles.push([u0, l1, u1]);
        }
    }
    for segment in 0..segments {
        let a = ring_vertex(rings - 1, segment);
        let b = ring_vertex(rings - 1, segment + 1);
        triangles.push([a, south, b]);
    }

    let mut area = 0.0;
    for tri in &triangles {
        let a = Vector3::from(vertices[tri[0]]);
        let b = Vector3::from(vertices[tri[1]]);
        let d = Vector3::from(vertices[tri[2]]);
        area += 0.5 * (b - a).cross(&(d - a)).norm();
    }
    let bbox_min = [c.x - radius, c.y - radius, c.z - radius];
    let bbox_max = [c.x + radius, c.y + radius, c.z + radius];
    BRepSolid {
        name: "uv_sphere".to_string(),
        vertices,
        faces: vec![BRepFace {
            face_id: 1,
            surface: AnalyticalSurface::Sphere { center, radius },
            triangles,
            normal: [0.0, 0.0, 1.0],
            centroid: [c.x, c.y, c.z],
            area_mm2: area,
            bbox_min,
            bbox_max,
            provenance_feature: "uv_sphere".to_string(),
            is_inner_cavity: false,
            cylinder_radius_mm: None,
        }],
        edges: vec![],
        exact_brep: None,
        volume_mm3: 4.0 / 3.0 * std::f64::consts::PI * radius * radius * radius,
        surface_area_mm2: area,
        center_of_mass: center,
        bbox_min,
        bbox_max,
        is_watertight: true,
    }
}

/// Independent fine-grid midpoint quadrature of the lattice indicator function.
fn lattice_volume_reference(
    envelope: &BRepSolid,
    kind: LatticeKind,
    cell_size_mm: f64,
    wall_thickness_mm: f64,
    samples: usize,
) -> f64 {
    let bmin = Vector3::from(envelope.bbox_min);
    let bmax = Vector3::from(envelope.bbox_max);
    let step = (bmax - bmin) / samples as f64;
    let cell_volume = step.x * step.y * step.z;
    let mut inside = 0usize;
    for i in 0..samples {
        for j in 0..samples {
            for k in 0..samples {
                let pt = bmin
                    + Vector3::new(
                        (i as f64 + 0.5) * step.x,
                        (j as f64 + 0.5) * step.y,
                        (k as f64 + 0.5) * step.z,
                    );
                let field =
                    eval_brep_box_sdf(envelope, pt).max(eval_tpms_sdf(kind, pt, cell_size_mm, wall_thickness_mm));
                if field < 0.0 {
                    inside += 1;
                }
            }
        }
    }
    inside as f64 * cell_volume
}

// ---------------------------------------------------------------------------
// T1: BVH acceleration must not change results versus brute force
// ---------------------------------------------------------------------------

#[test]
fn bvh_matches_brute_force() {
    let box_solid = make_box_brep(30.0, 20.0, 12.0, "box");
    let cylinder = make_cylinder_brep(8.0, 20.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cyl");

    for (name, solid, probe_min, probe_max) in [
        (
            "box",
            &box_solid,
            Vector3::new(-6.0, -6.0, -6.0),
            Vector3::new(36.0, 26.0, 18.0),
        ),
        (
            "cylinder",
            &cylinder,
            Vector3::new(-14.0, -14.0, -8.0),
            Vector3::new(14.0, 14.0, 32.0),
        ),
    ] {
        let index = BrepMeshDistanceIndex::new(solid);
        assert!(index.triangle_count() > 0, "{name}: no triangles");
        assert!(!index.is_empty());
        let points = random_points(probe_min, probe_max, 250, 0x5eed_1234_5678_9abc);
        let mut max_unsigned_delta = 0.0f64;
        let mut max_signed_delta = 0.0f64;
        for pt in &points {
            let bvh_unsigned = index.unsigned_distance(*pt);
            let bvh_signed = index.signed_distance(*pt);
            let brute_signed = eval_brep_mesh_sdf_brute_force(solid, *pt);
            max_unsigned_delta = max_unsigned_delta.max((bvh_unsigned - brute_signed.abs()).abs());
            max_signed_delta = max_signed_delta.max((bvh_signed - brute_signed).abs());
        }
        eprintln!(
            "[T1] {name}: triangles={} bvh_nodes={} samples={} max|Δunsigned|={max_unsigned_delta:.3e} max|Δsigned|={max_signed_delta:.3e}",
            index.triangle_count(),
            index.node_count(),
            points.len()
        );
        assert!(
            max_unsigned_delta < 1e-9,
            "{name}: BVH unsigned distance differs from brute force by {max_unsigned_delta:.3e}"
        );
        assert!(
            max_signed_delta < 1e-9,
            "{name}: BVH signed distance differs from brute force by {max_signed_delta:.3e}"
        );
        // A real tree was built: more than one node and fewer nodes than 2 per triangle.
        assert!(index.node_count() > 1, "{name}: BVH has a single node");
        assert!(
            index.node_count() < index.triangle_count() * 2 + 2,
            "{name}: BVH node count {} is not tree-like for {} triangles",
            index.node_count(),
            index.triangle_count()
        );
    }
}

// ---------------------------------------------------------------------------
// T2: analytic primitive SDF versus mesh SDF
// ---------------------------------------------------------------------------

#[test]
fn analytic_sdf_matches_mesh_sdf() {
    // Box: the mesh is exactly planar, so the two distances must agree to round-off.
    let box_solid = make_box_brep(40.0, 30.0, 20.0, "box");
    let box_shape = AnalyticSdf::Box {
        center: Vector3::new(20.0, 15.0, 10.0),
        half_extents: Vector3::new(20.0, 15.0, 10.0),
    };
    let box_index = BrepMeshDistanceIndex::new(&box_solid);
    let mut box_max = 0.0f64;
    for pt in random_points(
        Vector3::new(-15.0, -15.0, -15.0),
        Vector3::new(55.0, 45.0, 35.0),
        300,
        1,
    ) {
        let mesh = box_index.signed_distance(pt);
        let analytic = eval_analytic_sdf(&box_shape, pt);
        box_max = box_max.max((mesh - analytic).abs());
    }
    eprintln!("[T2] box: max |mesh - analytic| = {box_max:.3e} mm");
    assert!(box_max < 1e-9, "box mesh SDF vs analytic mismatch: {box_max:.3e}");

    // Cylinder: the B-Rep has 40 planar facets, expected faceting error r*(1-cos(pi/40)) ~ 0.031 mm.
    let cylinder = make_cylinder_brep(10.0, 24.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cyl");
    let cylinder_shape = AnalyticSdf::Cylinder {
        center: Vector3::new(0.0, 0.0, 12.0),
        axis: Vector3::z(),
        radius: 10.0,
        half_height: 12.0,
    };
    let cylinder_index = BrepMeshDistanceIndex::new(&cylinder);
    let mut cylinder_max = 0.0f64;
    for pt in random_points(Vector3::new(-18.0, -18.0, -8.0), Vector3::new(18.0, 18.0, 32.0), 300, 2) {
        let mesh = cylinder_index.signed_distance(pt);
        let analytic = eval_analytic_sdf(&cylinder_shape, pt);
        cylinder_max = cylinder_max.max((mesh - analytic).abs());
    }
    eprintln!("[T2] cylinder: max |mesh - analytic| = {cylinder_max:.3e} mm (40 facets)");
    assert!(
        cylinder_max < 0.06,
        "cylinder mesh SDF vs analytic exceeds faceting tolerance: {cylinder_max:.3e}"
    );

    // Sphere: a 48x24 UV sphere at r=20 has a chordal (sagitta) error of
    // r*(1-cos(pi/48)) = 0.043 mm per direction, so the combined bound is ~0.09 mm.
    let sphere = make_uv_sphere_brep([0.0, 0.0, 0.0], 20.0, 48, 24);
    let sphere_shape = AnalyticSdf::Sphere {
        center: Vector3::zeros(),
        radius: 20.0,
    };
    let sphere_index = BrepMeshDistanceIndex::new(&sphere);
    let mut sphere_max = 0.0f64;
    for pt in random_points(
        Vector3::new(-30.0, -30.0, -30.0),
        Vector3::new(30.0, 30.0, 30.0),
        300,
        3,
    ) {
        let mesh = sphere_index.signed_distance(pt);
        let analytic = eval_analytic_sdf(&sphere_shape, pt);
        sphere_max = sphere_max.max((mesh - analytic).abs());
    }
    eprintln!("[T2] sphere: max |mesh - analytic| = {sphere_max:.3e} mm (48x24 facets)");
    assert!(
        sphere_max < 0.12,
        "sphere mesh SDF vs analytic exceeds faceting tolerance: {sphere_max:.3e}"
    );
}

// ---------------------------------------------------------------------------
// T3: closed manifold mesh with shared vertices (resolution 16 and 24)
// ---------------------------------------------------------------------------

#[test]
fn surface_nets_mesh_is_closed_two_manifold() {
    // Wall = 9 mm on a 30 mm cell keeps the TPMS sheet thick enough for 16^3 and 24^3 sampling
    // to contain no ambiguous grid faces, so the extracted quad complex is a true 2-manifold.
    let envelope = make_box_brep(60.0, 60.0, 60.0, "box");
    for resolution in [16usize, 24] {
        let mesh = generate_lattice_infill_mesh(&envelope, LatticeKind::Gyroid, 30.0, 9.0, resolution);
        let triangles = triangle_count(&mesh);
        let vertices = vertex_count(&mesh);
        let (boundary, non_manifold, misoriented) = triangle_mesh_manifold_stats(&mesh.indices);
        assert!(triangles > 1000, "res={resolution}: only {triangles} triangles");
        eprintln!(
            "[T3] surface nets res={resolution}: triangles={triangles} vertices={vertices} boundary_edges={boundary} non_manifold_edges={non_manifold} misoriented_edges={misoriented} vertices/triangle={:.3}",
            vertices as f64 / triangles as f64
        );
        assert_eq!(
            boundary, 0,
            "res={resolution}: surface nets mesh is not closed ({boundary} boundary edges)"
        );
        assert_eq!(
            non_manifold, 0,
            "res={resolution}: surface nets mesh has {non_manifold} non-manifold edges"
        );
        assert_eq!(
            misoriented, 0,
            "res={resolution}: surface nets mesh has {misoriented} misoriented edges"
        );
        // Shared vertices: one vertex per surface cell instead of four per emitted quad.
        assert!(
            vertices < triangles,
            "res={resolution}: vertices ({vertices}) are not shared across faces (triangles {triangles})"
        );

        // The legacy voxel path duplicates four vertices per quad, so it cannot pass the
        // index-based closedness check that the new mesh passes.
        let legacy = generate_lattice_infill_mesh_voxel_legacy(&envelope, LatticeKind::Gyroid, 30.0, 9.0, resolution);
        let legacy_vertices = vertex_count(&legacy);
        let legacy_triangles = triangle_count(&legacy);
        let (legacy_boundary, _, _) = triangle_mesh_manifold_stats(&legacy.indices);
        eprintln!(
            "[T3] voxel legacy res={resolution}: triangles={legacy_triangles} vertices={legacy_vertices} boundary_edges={legacy_boundary} (expected 4 * quads)"
        );
        assert_eq!(
            legacy_vertices,
            legacy_triangles * 2,
            "legacy path is expected to emit 4 unshared vertices per quad"
        );
        assert!(
            legacy_boundary > 0,
            "legacy voxel quads unexpectedly pass index-level closedness"
        );
    }
}

// ---------------------------------------------------------------------------
// T4: normals are genuine SDF gradients, not axis-aligned voxel faces
// ---------------------------------------------------------------------------

#[test]
fn surface_nets_normals_are_not_axis_aligned() {
    let sphere = make_uv_sphere_brep([0.0, 0.0, 0.0], 25.0, 48, 24);
    let new = generate_lattice_infill_mesh(&sphere, LatticeKind::Gyroid, 20.0, 10.0, 20);
    let legacy = generate_lattice_infill_mesh_voxel_legacy(&sphere, LatticeKind::Gyroid, 20.0, 10.0, 20);
    let new_normals = unit_triangle_normals(&new);
    let legacy_normals = unit_triangle_normals(&legacy);
    let new_axis = axis_aligned_fraction(&new_normals);
    let legacy_axis = axis_aligned_fraction(&legacy_normals);
    let new_all3 = all_components_nonzero_fraction(&new_normals, 0.05);
    let legacy_all3 = all_components_nonzero_fraction(&legacy_normals, 0.05);
    let new_max_component = max_abs_component(&new_normals);
    let (agreement, area_agreement) = orientation_agreement(&new);
    let (new_boundary, new_non_manifold, _) = triangle_mesh_manifold_stats(&new.indices);
    eprintln!(
        "[T4] sphere envelope: new axis_aligned={new_axis:.4} all_components>=0.05={new_all3:.4} max|component|={new_max_component:.9} orientation={agreement:.4} area_weighted_orientation={area_agreement:.4} boundary={new_boundary} non_manifold={new_non_manifold} tris={}",
        triangle_count(&new)
    );
    eprintln!(
        "[T4] legacy      : axis_aligned={legacy_axis:.4} all_components>=0.05={legacy_all3:.4} tris={}",
        triangle_count(&legacy)
    );
    assert!(
        new_all3 > 0.5,
        "only {new_all3:.3} of surface-nets triangle normals have all three components non-zero"
    );
    assert_eq!(
        new_axis, 0.0,
        "{new_axis:.4} of surface-nets normals are exactly axis-aligned"
    );
    assert!(
        new_max_component < 1.0 - 1e-6,
        "a surface-nets normal is exactly ±X/±Y/±Z (max|component| = {new_max_component:.12})"
    );
    assert!(
        legacy_axis > 0.99,
        "legacy voxel normals were expected to be all axis-aligned, got {legacy_axis:.3}"
    );
    assert!(
        legacy_all3 < 0.01,
        "legacy voxel normals unexpectedly have three non-zero components ({legacy_all3:.3})"
    );
    assert_eq!(new_boundary, 0, "sphere-envelope surface-nets mesh is not closed");
    assert_eq!(
        new_non_manifold, 0,
        "sphere-envelope surface-nets mesh has non-manifold edges"
    );
    assert!(
        area_agreement > 0.9,
        "surface-nets winding disagrees with stored vertex normals over {:.2}% of surface area",
        (1.0 - area_agreement) * 100.0
    );
}

// ---------------------------------------------------------------------------
// T5: spherical envelope fit
// ---------------------------------------------------------------------------

#[test]
fn surface_nets_sphere_envelope_fit() {
    let radius = 20.0f64;
    let sphere = make_uv_sphere_brep([0.0, 0.0, 0.0], radius, 96, 48);

    // Solid infill: a wall thickness far above the TPMS amplitude makes the level set the envelope itself.
    let solid = generate_lattice_infill_mesh(&sphere, LatticeKind::Gyroid, 20.0, 200.0, 24);
    let vertices = vertex_count(&solid);
    assert!(vertices > 500, "solid-infill sphere emitted only {vertices} vertices");
    let mut max_radial_error = 0.0f64;
    for index in 0..vertices {
        let radial = mesh_vertex(&solid, index).norm();
        max_radial_error = max_radial_error.max((radial - radius).abs());
    }
    let solid_volume = mesh_signed_volume(&solid);
    let analytic_volume = 4.0 / 3.0 * std::f64::consts::PI * radius * radius * radius;
    let volume_error = (solid_volume - analytic_volume).abs() / analytic_volume;
    eprintln!(
        "[T5] solid-infill sphere: vertices={vertices} max |‖p-c‖-r|={max_radial_error:.4} mm volume={solid_volume:.2} mm3 analytic={analytic_volume:.2} mm3 err={:.3}%",
        volume_error * 100.0
    );
    assert!(
        max_radial_error < 0.1,
        "sphere-envelope vertices deviate from the sphere by {max_radial_error:.4} mm"
    );
    assert!(
        volume_error < 0.01,
        "solid-infill sphere volume error {:.3}% exceeds 1%",
        volume_error * 100.0
    );

    // Real lattice inside the same sphere: no vertex may escape the envelope by more than one cell.
    let lattice = generate_lattice_infill_mesh(&sphere, LatticeKind::Gyroid, 20.0, 10.0, 20);
    let lattice_vertices = vertex_count(&lattice);
    let cell = 2.0 * radius / 20.0;
    let mut max_overshoot = 0.0f64;
    for index in 0..lattice_vertices {
        max_overshoot = max_overshoot.max(mesh_vertex(&lattice, index).norm() - radius);
    }
    eprintln!(
        "[T5] lattice in sphere: vertices={lattice_vertices} max radial overshoot={max_overshoot:.4} mm (cell={cell:.3} mm)"
    );
    assert!(
        max_overshoot < cell,
        "lattice vertex escapes the sphere envelope by {max_overshoot:.4} mm"
    );
}

// ---------------------------------------------------------------------------
// T6: enclosed volume is positive and matches an independent quadrature reference
// ---------------------------------------------------------------------------

#[test]
fn surface_nets_enclosed_volume_is_positive_and_accurate() {
    let envelope = make_box_brep(60.0, 60.0, 60.0, "box");
    let (cell_size, wall, resolution) = (30.0, 9.0, 20usize);
    let mesh = generate_lattice_infill_mesh(&envelope, LatticeKind::Gyroid, cell_size, wall, resolution);
    let volume = mesh_signed_volume(&mesh);
    // 64^3 midpoint quadrature of the same indicator function. Its own truncation error is
    // O(h_ref * surface area) ~ 1%, so the test tolerance below is set to 3%.
    let reference = lattice_volume_reference(&envelope, LatticeKind::Gyroid, cell_size, wall, 64);
    let relative_error = (volume - reference).abs() / reference;
    eprintln!(
        "[T6] lattice volume: mesh={volume:.2} mm3 reference(64^3 midpoint)={reference:.2} mm3 rel_error={:.2}% triangles={}",
        relative_error * 100.0,
        triangle_count(&mesh)
    );
    assert!(
        volume > 0.0,
        "surface-nets lattice volume must be positive, got {volume:.3}"
    );
    assert!(
        relative_error < 0.03,
        "surface-nets lattice volume deviates from the reference by {:.2}%",
        relative_error * 100.0
    );
    assert!(
        volume < envelope.volume_mm3,
        "lattice volume {volume:.2} must be smaller than the envelope volume {:.2}",
        envelope.volume_mm3
    );
}

// ---------------------------------------------------------------------------
// T7: surface nets must be strictly better than the legacy voxel path
// ---------------------------------------------------------------------------

#[test]
fn surface_nets_beats_voxel_legacy() {
    let envelope = make_box_brep(60.0, 60.0, 60.0, "box");
    let (cell_size, wall, resolution) = (30.0, 9.0, 24usize);
    let field = |pt: Vector3<f64>| -> f64 {
        eval_brep_mesh_sdf(&envelope, pt).max(eval_tpms_sdf(LatticeKind::Gyroid, pt, cell_size, wall))
    };
    let new = generate_lattice_infill_mesh(&envelope, LatticeKind::Gyroid, cell_size, wall, resolution);
    let legacy = generate_lattice_infill_mesh_voxel_legacy(&envelope, LatticeKind::Gyroid, cell_size, wall, resolution);

    let new_error = mean_abs_sdf_at_triangle_centroids(&new, &field);
    let legacy_error = mean_abs_sdf_at_triangle_centroids(&legacy, &field);
    let new_normals = unit_triangle_normals(&new);
    let legacy_normals = unit_triangle_normals(&legacy);
    let new_axis = axis_aligned_fraction(&new_normals);
    let legacy_axis = axis_aligned_fraction(&legacy_normals);
    let (new_boundary, new_non_manifold, _) = triangle_mesh_manifold_stats(&new.indices);
    let (legacy_boundary, _, _) = triangle_mesh_manifold_stats(&legacy.indices);
    eprintln!(
        "[T7] res={resolution}: new tris={} mean|sdf|@centroid={new_error:.4} mm axis_aligned={new_axis:.4} boundary={new_boundary} non_manifold={new_non_manifold}",
        triangle_count(&new)
    );
    eprintln!(
        "[T7] res={resolution}: legacy tris={} mean|sdf|@centroid={legacy_error:.4} mm axis_aligned={legacy_axis:.4} boundary={legacy_boundary}",
        triangle_count(&legacy)
    );
    assert!(
        new_error < legacy_error * 0.5,
        "surface nets staircase error {new_error:.4} mm is not clearly better than legacy {legacy_error:.4} mm"
    );
    assert!(
        new_axis < 0.05,
        "surface-nets mesh still contains {new_axis:.3} axis-aligned normals"
    );
    assert!(
        legacy_axis > 0.99,
        "legacy voxel mesh was expected to be fully axis-aligned, got {legacy_axis:.3}"
    );
    assert_eq!(new_boundary, 0, "surface-nets mesh has {new_boundary} boundary edges");
    assert_eq!(
        new_non_manifold, 0,
        "surface-nets mesh has {new_non_manifold} non-manifold edges"
    );
    assert!(
        legacy_boundary > 0,
        "legacy voxel mesh unexpectedly passes index-level closedness"
    );
}

// ---------------------------------------------------------------------------
// T8: vertex attributes (normals unit length, non-constant crossing distance)
// ---------------------------------------------------------------------------

#[test]
fn surface_nets_vertex_attributes_are_geometric() {
    let envelope = make_box_brep(60.0, 60.0, 60.0, "box");
    let resolution = 20usize;
    let cell_size = 30.0;
    let wall = 9.0;
    let mesh = generate_lattice_infill_mesh(&envelope, LatticeKind::Gyroid, cell_size, wall, resolution);
    let vertices = vertex_count(&mesh);
    assert_eq!(mesh.normals.len(), vertices * 3);
    assert_eq!(mesh.dist_to_intersection.len(), vertices);
    assert_eq!(mesh.triangle_face_ids.len(), triangle_count(&mesh));

    let mut normal_min = f64::INFINITY;
    let mut normal_max = 0.0f64;
    for index in 0..vertices {
        let normal = Vector3::new(
            mesh.normals[index * 3] as f64,
            mesh.normals[index * 3 + 1] as f64,
            mesh.normals[index * 3 + 2] as f64,
        );
        let length = normal.norm();
        normal_min = normal_min.min(length);
        normal_max = normal_max.max(length);
    }
    let mut distance_min = f64::INFINITY;
    let mut distance_max = 0.0f64;
    let mut distance_sum = 0.0f64;
    let mut vertex_sdf_sum = 0.0f64;
    for index in 0..vertices {
        let distance = mesh.dist_to_intersection[index] as f64;
        distance_min = distance_min.min(distance);
        distance_max = distance_max.max(distance);
        distance_sum += distance;
        let pt = mesh_vertex(&mesh, index);
        vertex_sdf_sum += eval_brep_mesh_sdf(&envelope, pt)
            .max(eval_tpms_sdf(LatticeKind::Gyroid, pt, cell_size, wall))
            .abs();
    }
    let step = 60.0 / resolution as f64;
    let mean_crossing = distance_sum / vertices as f64;
    let mean_vertex_sdf = vertex_sdf_sum / vertices as f64;
    eprintln!(
        "[T8] vertices={vertices} normal_length_range=({normal_min:.6},{normal_max:.6}) crossing_distance_range=({distance_min:.4},{distance_max:.4}) mean_crossing_distance={mean_crossing:.4} mean|sdf(vertex)|={mean_vertex_sdf:.4} step={step:.2}"
    );
    assert!(
        (normal_min - 1.0).abs() < 1e-4 && (normal_max - 1.0).abs() < 1e-4,
        "vertex normals are not unit length: range ({normal_min:.6}, {normal_max:.6})"
    );
    // dist_to_intersection must be the interpolated crossing distance, not the legacy constant 1.0.
    assert!(
        distance_max - distance_min > 1e-3,
        "dist_to_intersection is constant ({distance_min:.6}..{distance_max:.6})"
    );
    assert!(
        (mean_crossing - 1.0).abs() > 0.05,
        "dist_to_intersection suspiciously constant at the legacy value 1.0 (mean {mean_crossing:.4})"
    );
    assert!(
        distance_max < 2.0 * step,
        "dist_to_intersection {distance_max:.4} exceeds the cell-diagonal bound {:.4}",
        2.0 * step
    );
    // QEF vertices sit close to the zero level set.
    assert!(
        mean_vertex_sdf < 0.5 * step,
        "mean |sdf(vertex)| is {mean_vertex_sdf:.4} mm, too far from the level set"
    );
}

// ---------------------------------------------------------------------------
// T9: performance guard — a resolution-24 build must stay within a measured bound
// ---------------------------------------------------------------------------

#[test]
fn surface_nets_resolution_24_builds_in_reasonable_time() {
    // Measured best-of-3 in a full `cargo test -p aether-kernel` run: ~565 ms in this debug
    // build. The bound is 3x that measurement; a per-sample BVH rebuild would be >20x slower.
    const BOUND_MS: f64 = 3.0 * 600.0;
    let envelope = make_box_brep(60.0, 60.0, 60.0, "box");
    // Warm up code paths / allocator before timing.
    let warmup = generate_lattice_infill_mesh(&envelope, LatticeKind::Gyroid, 30.0, 9.0, 8);
    assert!(triangle_count(&warmup) > 0);
    let mut best_ms = f64::INFINITY;
    let mut triangles = 0usize;
    for _ in 0..3 {
        let started = Instant::now();
        let mesh = generate_lattice_infill_mesh(&envelope, LatticeKind::Gyroid, 30.0, 9.0, 24);
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        triangles = triangle_count(&mesh);
        assert!(triangles > 1000);
        best_ms = best_ms.min(elapsed_ms);
    }
    eprintln!(
        "[T9] resolution-24 build: best-of-3 = {best_ms:.1} ms (bound {BOUND_MS:.0} ms) nodes={} triangles={triangles}",
        (24 + 3) * (24 + 3) * (24 + 3)
    );
    assert!(
        best_ms < BOUND_MS,
        "resolution-24 lattice build took {best_ms:.1} ms, above the {BOUND_MS:.0} ms bound"
    );
}
