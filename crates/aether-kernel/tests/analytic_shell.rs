//! T13e — general analytic B-Rep shelling.
//!
//! # What "correct shell" means here
//!
//! A shell of thickness `t` is the solid minus its erosion by `t`: the material left when every point
//! closer than `t` to the boundary is removed. For a body bounded by analytic surfaces (`Plane`,
//! `Cylinder`, `Sphere`, `Cone`) the inner boundary is the same surfaces offset by exactly `t`, so:
//!
//! * measured wall thickness sampled all round the body must be `t` (within the tessellation's chord
//!   error, asserted at 0.05 mm),
//! * the result must be watertight,
//! * the volume must equal the analytic `outer - inner` (asserted at 1 %),
//! * for a body that *has* a cavity (a tube), the cavity must be offset *outwards* by `t` too, not be
//!   approximated by a bounding envelope.
//!
//! The pre-change implementation offset *facet planes* through a vertex-normal least-squares solve
//! (which is exact only for trihedral planar corners) and, for any solid containing an inner cavity,
//! replaced the whole inner boundary with an axis-aligned bounding-box envelope minus cylindrical
//! sleeves. Those tests measure the tessellated result, so a tag or a bookkeeping trick cannot pass
//! them.

use aether_contracts::{ConstructiveOpKind, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain};
use aether_kernel::brep::{boolean_brep_fast, make_cylinder_brep, AnalyticalSurface, BRepFace, BRepSolid};
use aether_kernel::exact_features::revolve_profile_brep;
use aether_kernel::healing::apply_shell_with_self_healing;
use nalgebra::Vector3;

/// All intersections of the ray `origin + t*dir` with the solid's triangles, sorted and deduped.
fn ray_hits(solid: &BRepSolid, origin: [f64; 3], dir: [f64; 3]) -> Vec<f64> {
    let d = Vector3::from(dir).normalize();
    let o = Vector3::from(origin);
    let mut ts: Vec<f64> = Vec::new();
    for f in &solid.faces {
        for tri in &f.triangles {
            let a = Vector3::from(solid.vertices[tri[0]]);
            let b = Vector3::from(solid.vertices[tri[1]]);
            let c = Vector3::from(solid.vertices[tri[2]]);
            let e1 = b - a;
            let e2 = c - a;
            let h = d.cross(&e2);
            let det = e1.dot(&h);
            if det.abs() < 1e-14 {
                continue;
            }
            let inv = 1.0 / det;
            let s = o - a;
            let u = s.dot(&h) * inv;
            if !(-1e-12..=1.0 + 1e-12).contains(&u) {
                continue;
            }
            let q = s.cross(&e1);
            let v = d.dot(&q) * inv;
            if v < -1e-12 || u + v > 1.0 + 1e-12 {
                continue;
            }
            let t = e2.dot(&q) * inv;
            if t > 1e-9 {
                ts.push(t);
            }
        }
    }
    ts.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut out: Vec<f64> = Vec::new();
    for t in ts {
        if out.last().is_none_or(|p: &f64| (t - p).abs() > 1e-6) {
            out.push(t);
        }
    }
    out
}

/// Material spans crossed by a ray: pairs of consecutive hits.
fn ray_spans(solid: &BRepSolid, origin: [f64; 3], dir: [f64; 3]) -> Vec<f64> {
    let hits = ray_hits(solid, origin, dir);
    let (pairs, _rest) = hits.as_chunks::<2>();
    pairs.iter().map(|c| c[1] - c[0]).collect()
}

/// Wall spans of a body of revolution about +Z, measured along radial rays between facet vertices.
fn radial_wall_spans(solid: &BRepSolid, z: f64, azimuths: usize) -> Vec<f64> {
    let mut walls = Vec::new();
    for k in 0..azimuths {
        // Sample between facet vertices (n-gon vertices sit at k*2pi/n for the 40-gon builders).
        let phi = std::f64::consts::TAU * (k as f64 + 0.5) / azimuths as f64;
        let dir = [phi.cos(), phi.sin(), 0.0];
        walls.extend(ray_spans(solid, [0.0, 0.0, z], dir));
    }
    walls
}

fn min_max(v: &[f64]) -> (f64, f64) {
    v.iter()
        .copied()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)))
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if s.is_empty() {
        f64::NAN
    } else {
        s[s.len() / 2]
    }
}

/// Select faces whose normal is parallel to `dir` (both senses) — used to open both caps.
fn caps_selector(dir: [f64; 3]) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::NormalParallel {
            dir,
            angle_tol_deg: 1.0,
            bidirectional: true,
        },
    }
}

/// Selects nothing (a shell with no open face).
fn no_open_face_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::WithinSphere {
            center: [1.0e6, 1.0e6, 1.0e6],
            radius_mm: 1.0,
        },
    }
}

/// UV sphere expressed as a single `Sphere`-tagged face (the kernel has no sphere primitive).
fn make_uv_sphere(center: [f64; 3], radius: f64, rings: usize, segments: usize) -> BRepSolid {
    let c = Vector3::from(center);
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    vertices.push([c.x, c.y, c.z + radius]);
    for ring in 1..rings {
        let theta = std::f64::consts::PI * ring as f64 / rings as f64;
        let (z, r) = (radius * theta.cos(), radius * theta.sin());
        for segment in 0..segments {
            let phi = std::f64::consts::TAU * segment as f64 / segments as f64;
            vertices.push([c.x + r * phi.cos(), c.y + r * phi.sin(), c.z + z]);
        }
    }
    vertices.push([c.x, c.y, c.z - radius]);
    let north = 0usize;
    let south = vertices.len() - 1;
    let rv = |ring: usize, segment: usize| -> usize { 1 + (ring - 1) * segments + segment % segments };
    let mut triangles: Vec<[usize; 3]> = Vec::new();
    for segment in 0..segments {
        triangles.push([north, rv(1, segment), rv(1, segment + 1)]);
    }
    for ring in 1..rings - 1 {
        for segment in 0..segments {
            let (u0, u1) = (rv(ring, segment), rv(ring, segment + 1));
            let (l0, l1) = (rv(ring + 1, segment), rv(ring + 1, segment + 1));
            triangles.push([u0, l0, l1]);
            triangles.push([u0, l1, u1]);
        }
    }
    for segment in 0..segments {
        triangles.push([rv(rings - 1, segment), south, rv(rings - 1, segment + 1)]);
    }
    let mut bmin = [f64::INFINITY; 3];
    let mut bmax = [f64::NEG_INFINITY; 3];
    for v in &vertices {
        for k in 0..3 {
            bmin[k] = bmin[k].min(v[k]);
            bmax[k] = bmax[k].max(v[k]);
        }
    }
    BRepSolid {
        name: "uv_sphere".into(),
        vertices,
        faces: vec![BRepFace {
            face_id: 1,
            surface: AnalyticalSurface::Sphere { center, radius },
            triangles,
            normal: [0.0, 0.0, 1.0],
            centroid: center,
            area_mm2: 0.0,
            bbox_min: bmin,
            bbox_max: bmax,
            provenance_feature: "uv_sphere".into(),
            is_inner_cavity: false,
            cylinder_radius_mm: None,
        }],
        edges: vec![],
        exact_brep: None,
        volume_mm3: 4.0 / 3.0 * std::f64::consts::PI * radius * radius * radius,
        surface_area_mm2: 0.0,
        center_of_mass: center,
        bbox_min: bmin,
        bbox_max: bmax,
        is_watertight: true,
    }
}

// ---------------------------------------------------------------------------------------------------
// T13e-1: cylindrical faces — a hollow tube (coaxial bore) must be offset on *both* cylinders.
// ---------------------------------------------------------------------------------------------------

#[test]
fn analytic_shell_of_hollow_tube_has_constant_wall() {
    let (r_out, r_bore, h, t) = (20.0, 12.0, 50.0, 2.0);
    let outer = make_cylinder_brep(r_out, h, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "tube_outer");
    // Bore tool longer than the part so the cavity is a clean through bore.
    let bore = make_cylinder_brep(r_bore, h + 10.0, [0.0, 0.0, -5.0], [0.0, 0.0, 1.0], "tube_bore");
    let hollow = boolean_brep_fast(&outer, &bore, ConstructiveOpKind::BooleanSubtract, "tube_bore", false)
        .expect("bore subtraction")
        .0;
    assert!(hollow.is_watertight, "input hollow tube must be watertight");
    assert!(
        hollow.faces.iter().any(|f| f.is_inner_cavity),
        "input must expose a cavity face for the shell to offset"
    );

    // Both caps open => an open-ended tube.
    let open = caps_selector([0.0, 0.0, 1.0]);
    let open_ids = aether_kernel::selector::evaluate_selector(&hollow, &open).unwrap();
    assert_eq!(open_ids.len(), 2, "both end caps must be selected, got {open_ids:?}");
    let shell = apply_shell_with_self_healing(&hollow, &open, t, "tube_shell").expect("tube shell must succeed");

    // Two concentric walls (bore wall r 12..14, outer wall r 18..20) at 40 azimuths and three heights.
    let mut walls = Vec::new();
    for z in [10.0, 25.0, 40.0] {
        walls.extend(radial_wall_spans(&shell, z, 40));
    }
    let (lo, hi) = min_max(&walls);
    // Volume: pi(R^2 - (R-t)^2)h for each of the two walls.
    let expected = std::f64::consts::PI
        * ((r_bore + t) * (r_bore + t) - r_bore * r_bore + r_out * r_out - (r_out - t) * (r_out - t))
        * h;
    println!(
        "[T13e] hollow tube: {} wall samples over 3 heights x 40 azimuths, {lo:.6}..{hi:.6} mm \
         (requested {t}), volume {:.3} vs {:.3} mm^3 ({:+.3} %)",
        walls.len(),
        shell.volume_mm3,
        expected,
        100.0 * (shell.volume_mm3 - expected) / expected
    );
    println!("[T13e] hollow tube wall median {:.6} mm", median(&walls));

    assert!(shell.is_watertight, "shelled tube must stay watertight");
    assert_eq!(
        walls.len(),
        240,
        "expected two walls at each of 40 azimuths x 3 heights"
    );
    assert!(
        (lo - t).abs() <= 0.05 && (hi - t).abs() <= 0.05,
        "wall thickness over 40 azimuths spans {lo:.6}..{hi:.6} mm, requested {t} mm (tol 0.05)"
    );
    assert!(
        (shell.volume_mm3 - expected).abs() <= 0.01 * expected,
        "tube shell volume {:.3} mm^3 vs analytic {:.3} mm^3 ({:+.3} %)",
        shell.volume_mm3,
        expected,
        100.0 * (shell.volume_mm3 - expected) / expected
    );
}

// ---------------------------------------------------------------------------------------------------
// T13e-2: spherical faces — every inner-cavity vertex must be exactly on the offset sphere.
// ---------------------------------------------------------------------------------------------------

#[test]
fn analytic_shell_of_sphere_is_exactly_offset() {
    let (r, t) = (20.0, 3.0);
    let sphere = make_uv_sphere([0.0, 0.0, 0.0], r, 24, 48);
    let shell = apply_shell_with_self_healing(&sphere, &no_open_face_selector(), t, "sphere_shell")
        .expect("sphere shell must succeed");

    // The inner boundary is the sphere of radius r - t: every vertex of the cavity faces must sit on
    // it, not merely near it (a facet-plane least-squares offset leaves ~0.03 mm).
    let mut worst: f64 = 0.0;
    let mut refs = 0usize;
    for f in shell.faces.iter().filter(|f| f.is_inner_cavity) {
        for tri in &f.triangles {
            for &vi in tri {
                let p = Vector3::from(shell.vertices[vi]);
                worst = worst.max((p.norm() - (r - t)).abs());
                refs += 1;
            }
        }
    }
    // Wall thickness measured along many directions through the centre.
    let mut walls = Vec::new();
    for k in 0..64 {
        let zz = 1.0 - 2.0 * (k as f64 + 0.5) / 64.0;
        let rr = (1.0 - zz * zz).max(0.0).sqrt();
        let phi = std::f64::consts::PI * (1.0 + 5.0f64.sqrt()) * k as f64;
        walls.extend(ray_spans(&shell, [0.0, 0.0, 0.0], [rr * phi.cos(), rr * phi.sin(), zz]));
    }
    let (lo, hi) = min_max(&walls);
    let expected = 4.0 / 3.0 * std::f64::consts::PI * (r * r * r - (r - t) * (r - t) * (r - t));
    println!(
        "[T13e] sphere: inner-vertex deviation {worst:.3e} mm over {refs} refs, walls {lo:.6}..{hi:.6} mm \
         over {} samples (requested {t}), volume {:.3} vs {:.3} mm^3 ({:+.3} %)",
        walls.len(),
        shell.volume_mm3,
        expected,
        100.0 * (shell.volume_mm3 - expected) / expected
    );
    println!("[T13e] sphere wall median {:.6} mm", median(&walls));

    assert!(shell.is_watertight, "shelled sphere must stay watertight");
    assert!(refs > 0, "shell must expose an inner cavity face");
    assert!(
        worst <= 1e-9,
        "inner cavity deviates {worst:.3e} mm from the exact offset sphere of radius {} ({refs} vertex refs)",
        r - t
    );
    assert!(
        (lo - t).abs() <= 0.05 && (hi - t).abs() <= 0.05,
        "sphere wall thickness along 64 directions spans {lo:.6}..{hi:.6} mm, requested {t} mm (tol 0.05)"
    );
    assert!(
        (shell.volume_mm3 - expected).abs() <= 0.01 * expected,
        "sphere shell volume {:.3} mm^3 vs analytic {:.3} mm^3 ({:+.3} %)",
        shell.volume_mm3,
        expected,
        100.0 * (shell.volume_mm3 - expected) / expected
    );
}

// ---------------------------------------------------------------------------------------------------
// T13e-3: conical faces — a hollow frustum with a parallel conical bore.
// ---------------------------------------------------------------------------------------------------

#[test]
fn analytic_shell_of_conical_frustum_has_constant_wall() {
    let (h, t) = (40.0, 2.0);
    // Slope dr/dz = 10/40 = 0.25 for both cones, so the wall is a parallel conical shell.
    // Four bands per cone: a single tall band is a *warped* quad (its azimuthal chord sags more at the
    // top than at the bottom), and the fan triangulation of that warp alone moves a ray-sampled wall by
    // ~0.05 mm. Subdividing keeps the input mesh faithful so the measurement reflects the shell.
    let mut outer_profile = vec![[0.0, 0.0], [15.0, 0.0]];
    let mut bore_profile = vec![[0.0, -5.0], [3.75, -5.0]];
    for band in 1..=4 {
        let z = h * band as f64 / 4.0;
        outer_profile.push([15.0 + 0.25 * z, z]);
        bore_profile.push([3.75 + 0.25 * (z + 5.0), z]);
    }
    outer_profile.push([0.0, h]);
    bore_profile.push([0.0, h + 5.0]);
    let outer = revolve_profile_brep(&outer_profile, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 360.0, "frustum_outer")
        .expect("outer frustum");
    // Bore cone extended 5 mm beyond each cap (same 0.25 slope) so no cap plane is shared with the
    // outer frustum: a coplanar cap pair would make the boolean emit degenerate cavity faces.
    let bore = revolve_profile_brep(&bore_profile, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 360.0, "frustum_bore")
        .expect("bore cone");
    let hollow = boolean_brep_fast(
        &outer,
        &bore,
        ConstructiveOpKind::BooleanSubtract,
        "frustum_bore",
        false,
    )
    .expect("bore subtraction")
    .0;
    assert!(hollow.is_watertight);
    assert!(
        hollow
            .faces
            .iter()
            .any(|f| f.surface.kind_tag() == aether_contracts::SurfaceTypeTag::Cone && f.is_inner_cavity),
        "the bore must be a conical cavity face"
    );

    let shell = apply_shell_with_self_healing(&hollow, &no_open_face_selector(), t, "frustum_shell")
        .expect("frustum shell must succeed");

    // Radially measured wall = t / cos(slant); convert the radial span back to a perpendicular thickness.
    let slant = (10.0f64 / h).atan();
    let mut walls = Vec::new();
    for z in [10.0, 20.0, 30.0] {
        walls.extend(radial_wall_spans(&shell, z, 40).into_iter().map(|w| w * slant.cos()));
    }
    let (lo, hi) = min_max(&walls);

    // Exactness of the inner boundary: every vertex of the *new* conical cavity faces must sit exactly
    // `t` (perpendicular) inside its supporting cone. A facet-plane least-squares offset (the
    // pre-change implementation) misses this by ~0.03 mm; this check does not depend on ray sampling.
    // Only the new inner boundary is checked: the input already exposes the bore cone as a cavity face
    // and that original surface legitimately stays on the outer boundary of the shell.
    let (r_o, r_b, slope) = (15.0f64, 5.0f64, 10.0 / h);
    let mut worst_vertex: f64 = 0.0;
    let mut vertex_refs = 0usize;
    for f in shell
        .faces
        .iter()
        .filter(|f| f.is_inner_cavity && f.provenance_feature == "frustum_shell")
    {
        if f.surface.kind_tag() != aether_contracts::SurfaceTypeTag::Cone {
            continue;
        }
        for tri in &f.triangles {
            for &vi in tri {
                let p = Vector3::from(shell.vertices[vi]);
                let rho = p.x.hypot(p.y);
                let mid = 0.5 * (r_o + r_b) + slope * p.z;
                let d = if rho > mid {
                    (r_o + slope * p.z - rho) * slant.cos()
                } else {
                    (rho - (r_b + slope * p.z)) * slant.cos()
                };
                worst_vertex = worst_vertex.max((d - t).abs());
                vertex_refs += 1;
            }
        }
    }

    // Analytic shell volume: pi * integral over the eroded region of (r_outer^2 - r_bore^2) dz.
    // The erosion keeps t <= z <= h - t, the outer cone moves in by t/cos(slant) and the bore cone out.
    let radial_offset = t / slant.cos();
    let dz = h - 2.0 * t;
    let z_mid = h / 2.0;
    let core_sum = |z: f64| (15.0 + 0.25 * z - radial_offset) + (5.0 + 0.25 * z + radial_offset);
    let core_diff = 10.0 - 2.0 * radial_offset;
    let core_volume = std::f64::consts::PI * core_diff * core_sum(z_mid) * dz;
    let outer_volume = std::f64::consts::PI * 10.0 * (20.0 + 0.5 * z_mid) * h;
    let expected = outer_volume - core_volume;
    println!(
        "[T13e] hollow frustum: perpendicular walls {lo:.6}..{hi:.6} mm over {} samples (requested {t}), \
         inner-cone vertex deviation {worst_vertex:.3e} mm over {vertex_refs} refs, \
         volume {:.3} vs {:.3} mm^3 ({:+.3} %)",
        walls.len(),
        shell.volume_mm3,
        expected,
        100.0 * (shell.volume_mm3 - expected) / expected
    );
    println!("[T13e] hollow frustum wall median {:.6} mm", median(&walls));

    assert!(shell.is_watertight, "shelled frustum must stay watertight");
    assert_eq!(
        walls.len(),
        240,
        "expected two conical walls at each of 40 azimuths x 3 heights"
    );
    assert!(
        (lo - t).abs() <= 0.05 && (hi - t).abs() <= 0.05,
        "perpendicular wall thickness over 40 azimuths spans {lo:.6}..{hi:.6} mm, requested {t} mm (tol 0.05)"
    );
    assert!(vertex_refs > 0, "shell must expose conical cavity faces");
    assert!(
        worst_vertex <= 1e-9,
        "a conical cavity vertex is {worst_vertex:.3e} mm off the exact t={t} mm offset cone \
         ({vertex_refs} vertex refs)"
    );
    assert!(
        (shell.volume_mm3 - expected).abs() <= 0.01 * expected,
        "frustum shell volume {:.3} mm^3 vs analytic {:.3} mm^3 ({:+.3} %)",
        shell.volume_mm3,
        expected,
        100.0 * (shell.volume_mm3 - expected) / expected
    );
}
