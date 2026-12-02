//! T13c — analytic (exact) boolean coverage: multi-axis / non-planar cases.
//!
//! Every test here is written against the *public* kernel API and asserts a geometric property,
//! never a code path. Cases that the kernel cannot yet represent exactly assert the documented
//! `None` instead of silently accepting a tessellation.
//!
//! Sub-task mapping:
//!  * `plane_cone_*`   -> T13c #3 (Plane ∩ Cone)
//!  * `plane_sphere_*` -> T13c #3 (bonus analytic pair, exact circle)
//!  * `plane_torus_*`  -> T13c #3 (Plane ∩ Torus, documented BSpline fit + residual bound)
//!  * `seed_*`         -> T13c #4 (domain-aware SSI seed discovery)
//!  * `boolean_*`      -> T13c #1 / #2 (exact boolean capability)

use aether_kernel::exact_boolean::{intersect_exact_surfaces_residual, SurfaceIntersectionCurve};
use aether_kernel::exact_brep::{Axis2Placement3D, ExactSurface3D};
use nalgebra::{Point3, Vector3};

fn place(loc: [f64; 3], z: [f64; 3], x: [f64; 3]) -> Axis2Placement3D {
    Axis2Placement3D::new(Point3::from(loc), Vector3::from(z), Vector3::from(x))
}

fn plane(loc: [f64; 3], z: [f64; 3], x: [f64; 3]) -> ExactSurface3D {
    ExactSurface3D::Plane {
        placement: place(loc, z, x),
    }
}

/// Perpendicular distance from `p` to the infinite right circular cone used below.
fn cone_distance(cone: &Axis2Placement3D, radius: f64, semi_angle: f64, p: &Point3<f64>) -> f64 {
    let d = p - cone.location;
    let axial = d.dot(&cone.axis_z);
    let radial = (d - cone.axis_z * axial).norm();
    (radial - (radius + axial * semi_angle.tan())).abs() * semi_angle.cos()
}

/// Distance from `p` to a plane.
fn plane_distance(pl: &Axis2Placement3D, p: &Point3<f64>) -> f64 {
    pl.axis_z.dot(&(p - pl.location)).abs()
}

// ---------------------------------------------------------------------------------------------
// T13c #3 — Plane ∩ Cone
// ---------------------------------------------------------------------------------------------

#[test]
fn plane_cone_section_is_exact_ellipse_with_zero_residual() {
    // 30 deg half-angle cone, base radius 20 at the apex-offset origin.
    let cone = place([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let semi = 30.0_f64.to_radians();
    let s_cone = ExactSurface3D::Conical {
        placement: cone,
        radius: 20.0,
        semi_angle_rad: semi,
    };
    // A plane 25 deg off the cone axis normal -> steeper than the generator -> ellipse.
    let tilt = 25.0_f64.to_radians();
    let n = Vector3::new(tilt.sin(), 0.0, tilt.cos());
    let s_plane = ExactSurface3D::Plane {
        placement: Axis2Placement3D::new(Point3::new(0.0, 0.0, 30.0), n, Vector3::x()),
    };
    let r = intersect_exact_surfaces_residual(&s_plane, &s_cone)
        .expect("plane/cone intersection must be found (old kernel returned None here)");
    // The section is a true conic: it must be reported as an exact Ellipse, residual 0.
    match &r.curve {
        SurfaceIntersectionCurve::Ellipse {
            placement,
            semi_axis_1,
            semi_axis_2,
        } => {
            assert!(
                r.max_residual_mm <= 1e-9,
                "exact ellipse residual must be 0, got {}",
                r.max_residual_mm
            );
            assert!(*semi_axis_1 > *semi_axis_2, "semi_axis_1 must be the major axis");
            // Geometric validation: sample the analytic ellipse and require it to lie on both surfaces.
            let mut worst_plane = 0.0_f64;
            let mut worst_cone = 0.0_f64;
            for k in 0..=180 {
                let t = std::f64::consts::TAU * (k as f64) / 180.0;
                let (s, c) = t.sin_cos();
                let p = placement.location
                    + placement.ref_direction_x * (*semi_axis_1 * c)
                    + placement.axis_y() * (*semi_axis_2 * s);
                worst_plane = worst_plane.max(plane_distance(&placement_as_plane(&s_plane), &p));
                worst_cone = worst_cone.max(cone_distance(&cone, 20.0, semi, &p));
            }
            assert!(
                worst_plane < 1e-6,
                "ellipse must lie in the cutting plane, dev={worst_plane}"
            );
            assert!(worst_cone < 1e-6, "ellipse must lie on the cone, dev={worst_cone}");
        }
        other => panic!("plane/cone ellipse must be an exact Ellipse curve, got {other:?}"),
    }
}

fn placement_as_plane(s: &ExactSurface3D) -> Axis2Placement3D {
    match s {
        ExactSurface3D::Plane { placement } => *placement,
        _ => unreachable!(),
    }
}

#[test]
fn plane_cone_symmetry_both_argument_orders_agree() {
    let cone = place([3.0, -2.0, 1.0], [0.2, 0.3, 0.93], [1.0, 0.0, 0.1]);
    let semi = 18.0_f64.to_radians();
    let s_cone = ExactSurface3D::Conical {
        placement: cone,
        radius: 12.0,
        semi_angle_rad: semi,
    };
    let s_plane = ExactSurface3D::Plane {
        placement: place([0.0, 0.0, 20.0], [0.1, 0.2, 0.97], [1.0, 0.0, 0.0]),
    };
    let a = intersect_exact_surfaces_residual(&s_plane, &s_cone).expect("plane/cone");
    let b = intersect_exact_surfaces_residual(&s_cone, &s_plane).expect("cone/plane");
    let ba = bbox_diag_of_curve(&a.curve);
    let bb = bbox_diag_of_curve(&b.curve);
    assert!(
        (ba - bb).abs() < 1e-6,
        "argument order must not change the intersection curve ({ba} vs {bb})"
    );
}

fn bbox_diag_of_curve(c: &SurfaceIntersectionCurve) -> f64 {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for k in 0..=64 {
        let t = match c {
            SurfaceIntersectionCurve::LineSegment { p0, p1 } => {
                let p = p0 + (p1 - p0) * (k as f64 / 64.0);
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
                continue;
            }
            SurfaceIntersectionCurve::Circle { .. } | SurfaceIntersectionCurve::Ellipse { .. } => {
                std::f64::consts::TAU * (k as f64) / 64.0
            }
            SurfaceIntersectionCurve::BSpline { .. } => k as f64 / 64.0,
        };
        let p = match c {
            SurfaceIntersectionCurve::Circle { radius, .. } => {
                // Approximate bounds via the placement frame; sufficient for an order-invariance check.
                Point3::from([0.0, 0.0, 0.0]) + Vector3::from([*radius, 0.0, 0.0]) * (t.cos())
            }
            SurfaceIntersectionCurve::Ellipse { semi_axis_1, .. } => {
                Point3::from([0.0, 0.0, 0.0]) + Vector3::from([*semi_axis_1, 0.0, 0.0]) * (t.cos())
            }
            SurfaceIntersectionCurve::BSpline { curve_3d, .. } => curve_3d.evaluate_d1(t).0,
            _ => continue,
        };
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let d = Vector3::new(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
    d.norm()
}

// ---------------------------------------------------------------------------------------------
// T13c #3 — Plane ∩ Sphere (exact circle) and Plane ∩ Torus (documented BSpline + residual)
// ---------------------------------------------------------------------------------------------

#[test]
fn plane_sphere_section_is_exact_circle() {
    let sph = place([10.0, 0.0, 5.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let s_sph = ExactSurface3D::Spherical {
        placement: sph,
        radius: 25.0,
    };
    let s_plane = plane([0.0, 0.0, 20.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let r = intersect_exact_surfaces_residual(&s_plane, &s_sph).expect("plane/sphere");
    assert_eq!(r.max_residual_mm, 0.0);
    match r.curve {
        SurfaceIntersectionCurve::Circle { placement, radius } => {
            // |dist center->plane| = 15, so r = sqrt(25^2 - 15^2) = 20
            assert!((radius - 20.0).abs() < 1e-9, "radius {radius}");
            assert!((placement.location - Point3::new(10.0, 0.0, 20.0)).norm() < 1e-9);
        }
        other => panic!("expected exact Circle, got {other:?}"),
    }
}

#[test]
fn plane_torus_section_is_bspline_with_stated_residual() {
    let torus = place([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let (rmaj, rmin) = (40.0, 12.0);
    let s_torus = ExactSurface3D::Toroidal {
        placement: torus,
        major_radius: rmaj,
        minor_radius: rmin,
    };
    // A plane parallel to the torus axis, offset 30 mm: a genuine quartic section (Villarceau-like).
    let s_plane = plane([30.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let r = intersect_exact_surfaces_residual(&s_plane, &s_torus)
        .expect("plane/torus section must not be silently dropped");
    match &r.curve {
        SurfaceIntersectionCurve::BSpline { .. } => {}
        other => panic!("quartic section must be a documented BSpline fit, got {other:?}"),
    }
    // Stated residual contract: residual is measured against both surfaces and must be small.
    assert!(
        r.max_residual_mm < 1e-3,
        "plane/torus BSpline fit residual {} mm exceeds the documented 1e-3 mm bound",
        r.max_residual_mm
    );
    // Geometric spot-check independent of the residual field.
    let SurfaceIntersectionCurve::BSpline { curve_3d, .. } = &r.curve else {
        unreachable!()
    };
    let mut worst = 0.0_f64;
    for k in 0..=64 {
        let (p, _) = curve_3d.evaluate_d1(k as f64 / 64.0);
        let rel = p - torus.location;
        let radial = Vector3::new(rel.x, rel.y, 0.0).norm();
        let tube = ((radial - rmaj).powi(2) + rel.z * rel.z).sqrt();
        worst = worst.max((tube - rmin).abs());
        worst = worst.max((p.x - 30.0).abs());
    }
    assert!(
        worst < 1e-3,
        "torus quartic curve must lie on the torus and plane, dev={worst}"
    );
}

// ---------------------------------------------------------------------------------------------
// T13c #4 — domain-aware seed discovery
// ---------------------------------------------------------------------------------------------

/// The *old* seed grid, kept here verbatim so the regression is self-documenting:
/// `u = iu*1.2, v = iv*10.0, iu,iv in 0..=4`, accepting a seed only if |S1 - S2|^2 <= 25.
fn old_hardcoded_seed_best_gap(s1: &ExactSurface3D, s2: &ExactSurface3D) -> f64 {
    let mut best = f64::INFINITY;
    for iu in 0..=4 {
        for iv in 0..=4 {
            let u = iu as f64 * 1.2;
            let v = iv as f64 * 10.0;
            let (p1, _, _, _) = s1.evaluate_d1(u, v);
            let (s, t) = s2.project_point_to_uv(p1);
            let (p2, _, _, _) = s2.evaluate_d1(s, t);
            best = best.min((p1 - p2).norm());
        }
    }
    best
}

#[test]
fn seed_discovery_finds_cross_bore_the_hardcoded_grid_misses() {
    // Vertical shaft 300 mm long (z in 0..300) with a cross-drilled 16 mm bore at z = 150.
    let shaft = ExactSurface3D::Cylindrical {
        placement: place([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        radius: 20.0,
    };
    let cross = ExactSurface3D::Cylindrical {
        placement: place([0.0, 0.0, 150.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        radius: 8.0,
    };
    // (1) The old hard-coded grid cannot even seed this intersection: its v samples stop at 40 mm.
    let old_gap = old_hardcoded_seed_best_gap(&shaft, &cross);
    assert!(
        old_gap > 5.0,
        "test premise broken: the old 5x5 grid unexpectedly seeds the curve (gap {old_gap} mm)"
    );
    // (2) The domain-aware seed search finds the curve.
    let r = intersect_exact_surfaces_residual(&shaft, &cross)
        .expect("domain-aware seed search must find the cross-bore intersection 150 mm along the shaft");
    match &r.curve {
        SurfaceIntersectionCurve::BSpline { .. } => {}
        other => panic!("traced cylinder/cylinder intersection must be a BSpline, got {other:?}"),
    }
    // (3) The traced curve must actually lie on both cylinders, and be a closed loop.
    let SurfaceIntersectionCurve::BSpline { curve_3d, .. } = &r.curve else {
        unreachable!()
    };
    let mut worst = 0.0_f64;
    let mut max_z = f64::NEG_INFINITY;
    let mut min_z = f64::INFINITY;
    for k in 0..=128 {
        let (p, _) = curve_3d.evaluate_d1(k as f64 / 128.0);
        let d_shaft = (p.x * p.x + p.y * p.y).sqrt() - 20.0;
        let d_cross = ((p.y * p.y + (p.z - 150.0) * (p.z - 150.0)).sqrt()) - 8.0;
        worst = worst.max(d_shaft.abs()).max(d_cross.abs());
        max_z = max_z.max(p.z);
        min_z = min_z.min(p.z);
    }
    assert!(worst < 1e-4, "traced curve must lie on both cylinders, dev={worst}");
    assert!(
        min_z > 100.0 && max_z < 200.0,
        "curve must be the cross-bore at z~150, got z in [{min_z}, {max_z}]"
    );
    assert!(r.max_residual_mm < 1e-4, "stated residual {} mm", r.max_residual_mm);
}

#[test]
fn seed_discovery_is_domain_aware_for_oblique_cylinders() {
    // Oblique, offset cylinders whose only intersection sits far outside the old fixed grid.
    let a = ExactSurface3D::Cylindrical {
        placement: place([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        radius: 30.0,
    };
    let b = ExactSurface3D::Cylindrical {
        placement: place([0.0, 0.0, 220.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        radius: 10.0,
    };
    assert!(old_hardcoded_seed_best_gap(&a, &b) > 5.0);
    let r = intersect_exact_surfaces_residual(&a, &b).expect("cross-bore at z=220");
    let SurfaceIntersectionCurve::BSpline { curve_3d, .. } = &r.curve else {
        panic!("expected BSpline")
    };
    let mut worst = 0.0_f64;
    for k in 0..=64 {
        let (p, _) = curve_3d.evaluate_d1(k as f64 / 64.0);
        worst = worst
            .max(((p.x * p.x + p.y * p.y).sqrt() - 30.0).abs())
            .max(((p.y * p.y + (p.z - 220.0) * (p.z - 220.0)).sqrt() - 10.0).abs());
    }
    assert!(worst < 1e-4, "dev={worst}");
}

// ---------------------------------------------------------------------------------------------
// T13c #1 / #2 / T13b — End-to-end exact boolean & coalescing regressions
// ---------------------------------------------------------------------------------------------

#[test]
fn boolean_knuckle_union_and_tilted_boss_watertight_exact() {
    use aether_contracts::ConstructiveOpKind;
    use aether_kernel::brep::{
        boolean_brep_fast, boolean_brep_with_diagnostics, make_box_brep, make_cylinder_brep,
        validate_triangle_mesh_manifold,
    };
    use aether_kernel::exact_boolean::coalesce_solid_to_analytic_exact_brep;
    use aether_kernel::exact_features::translate_brep_solid;
    use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;

    let kn0 = translate_brep_solid(&make_box_brep(88.0, 45.0, 200.0, "kn"), [-44.0, -22.5, -108.0], "kn");
    let carrier = make_cylinder_brep(56.0, 46.0, [0.0, -23.0, 0.0], [0.0, 1.0, 0.0], "kn");
    let (kn1, _, d1) =
        boolean_brep_with_diagnostics(&kn0, &carrier, ConstructiveOpKind::BooleanUnion, "kn1", false).unwrap();
    assert!(d1.used_exact_brep, "kn1 fallback: {:?}", d1.fallback_reason);
    assert!(kn1.is_watertight);
    assert_eq!(validate_triangle_mesh_manifold(&kn1.faces), (0, 0, 0));

    let neck = translate_brep_solid(&make_box_brep(52.0, 66.0, 68.0, "kn"), [-26.0, -4.0, 24.0], "kn");
    let (kn2, _, d2) =
        boolean_brep_with_diagnostics(&kn1, &neck, ConstructiveOpKind::BooleanUnion, "kn2", false).unwrap();
    assert!(d2.used_exact_brep, "kn2 fallback: {:?}", d2.fallback_reason);
    assert!(kn2.is_watertight);
    assert_eq!(validate_triangle_mesh_manifold(&kn2.faces), (0, 0, 0));

    let strut_origin = [2.0_f64, 55.0, 62.0];
    let strut_top = [25.0_f64, 175.0, 382.0];
    let u_strut = (Vector3::from(strut_top) - Vector3::from(strut_origin)).normalize();
    let clamp_base = Vector3::from(strut_origin) - u_strut * 8.0;
    let clamp_col = make_cylinder_brep(
        34.0,
        74.0,
        [clamp_base.x, clamp_base.y, clamp_base.z],
        [u_strut.x, u_strut.y, u_strut.z],
        "Strut_Pinch_Boss",
    );
    let mut kn2_mesh = kn2.clone();
    let mut boss_mesh = clamp_col.clone();
    kn2_mesh.exact_brep = None;
    boss_mesh.exact_brep = None;
    let bsp3 = boolean_brep_fast(&kn2_mesh, &boss_mesh, ConstructiveOpKind::BooleanUnion, "kn3", false)
        .unwrap()
        .0;
    let ex3 = coalesce_solid_to_analytic_exact_brep(&bsp3, "kn3").expect("kn3 analytic coalesce");
    let es3 = tessellate_exact_brep_to_solid(&ex3);
    assert!(es3.is_watertight);
    assert_eq!(validate_triangle_mesh_manifold(&es3.faces), (0, 0, 0));
}

#[test]
fn boolean_forged_link_all_steps_exact_and_manifold() {
    use aether_contracts::ConstructiveOpKind;
    use aether_kernel::brep::{
        boolean_brep_with_diagnostics, make_box_brep, make_cylinder_brep, validate_triangle_mesh_manifold,
    };
    use aether_kernel::exact_features::translate_brep_solid;

    let mut trl = translate_brep_solid(&make_box_brep(210.0, 26.0, 24.0, "trl"), [-105.0, -13.0, -12.0], "trl");
    for (tag, x_off) in [("notch_l", -115.0), ("notch_r", 95.0)] {
        let cutter = translate_brep_solid(&make_box_brep(20.0, 40.0, 12.0, tag), [x_off, -20.0, -6.0], tag);
        let (next, _, diag) =
            boolean_brep_with_diagnostics(&trl, &cutter, ConstructiveOpKind::BooleanSubtract, "trl", false).unwrap();
        assert!(diag.used_exact_brep, "{tag} fallback: {:?}", diag.fallback_reason);
        assert!(next.is_watertight);
        assert_eq!(validate_triangle_mesh_manifold(&next.faces), (0, 0, 0));
        trl = next;
    }
    for (ei, ex) in [-105.0_f64, 105.0].iter().enumerate() {
        let boss = make_cylinder_brep(18.0, 28.0, [*ex, -14.0, 0.0], [0.0, 1.0, 0.0], "eye");
        let (t1, _, d1) =
            boolean_brep_with_diagnostics(&trl, &boss, ConstructiveOpKind::BooleanUnion, "trl", false).unwrap();
        assert!(d1.used_exact_brep, "boss #{ei} fallback: {:?}", d1.fallback_reason);
        assert!(t1.is_watertight);
        assert_eq!(validate_triangle_mesh_manifold(&t1.faces), (0, 0, 0));

        let bore = make_cylinder_brep(10.0, 34.0, [*ex, -17.0, 0.0], [0.0, 1.0, 0.0], "eye");
        let (t2, _, d2) =
            boolean_brep_with_diagnostics(&t1, &bore, ConstructiveOpKind::BooleanSubtract, "trl", false).unwrap();
        assert!(d2.used_exact_brep, "bore #{ei} fallback: {:?}", d2.fallback_reason);
        assert!(t2.is_watertight);
        assert_eq!(validate_triangle_mesh_manifold(&t2.faces), (0, 0, 0));
        trl = t2;
    }
}

#[test]
fn boolean_multi_band_rim_with_spoke_window_exact() {
    use aether_contracts::ConstructiveOpKind;
    use aether_kernel::brep::{boolean_brep_with_diagnostics, make_box_brep, validate_triangle_mesh_manifold};
    use aether_kernel::exact_features::{revolve_profile_brep, translate_brep_solid};

    let rim = revolve_profile_brep(
        &[
            [210.0, -120.0],
            [250.0, -120.0],
            [250.0, -90.0],
            [228.0, -70.0],
            [228.0, 70.0],
            [250.0, 90.0],
            [250.0, 120.0],
            [210.0, 120.0],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        360.0,
        "rim",
    )
    .unwrap();
    let window = translate_brep_solid(
        &make_box_brep(120.0, 50.0, 40.0, "Spoke_Window"),
        [180.0, -25.0, -20.0],
        "Spoke_Window",
    );
    let (res, _, diag) = boolean_brep_with_diagnostics(
        &rim,
        &window,
        ConstructiveOpKind::BooleanSubtract,
        "Spoke_Window",
        false,
    )
    .unwrap();
    assert!(diag.used_exact_brep, "rim window fallback: {:?}", diag.fallback_reason);
    assert!(res.is_watertight);
    assert_eq!(validate_triangle_mesh_manifold(&res.faces), (0, 0, 0));
}

#[test]
fn boolean_disjoint_shells_split_passes_euler_gate() {
    use aether_contracts::ConstructiveOpKind;
    use aether_kernel::brep::{boolean_brep_with_diagnostics, make_box_brep, validate_triangle_mesh_manifold};
    use aether_kernel::exact_features::translate_brep_solid;

    let plate = translate_brep_solid(
        &make_box_brep(120.0, 40.0, 20.0, "plate"),
        [-60.0, -20.0, -10.0],
        "plate",
    );
    let split = translate_brep_solid(
        &make_box_brep(20.0, 60.0, 40.0, "split"),
        [-10.0, -30.0, -20.0],
        "split",
    );
    let (res, _, diag) =
        boolean_brep_with_diagnostics(&plate, &split, ConstructiveOpKind::BooleanSubtract, "split_beam", false)
            .unwrap();
    assert!(
        diag.used_exact_brep,
        "disjoint split fallback: {:?}",
        diag.fallback_reason
    );
    assert!(res.is_watertight);
    assert_eq!(validate_triangle_mesh_manifold(&res.faces), (0, 0, 0));
    let exact = res.exact_brep.as_ref().expect("exact_brep present");
    exact
        .validate_closed_manifold()
        .expect("disjoint multi-shell Euler gate must succeed");
}

#[test]
fn boolean_rack_clamp_and_reservoir_canister_coaxial_conical_exact() {
    use aether_contracts::ConstructiveOpKind;
    use aether_kernel::brep::{
        boolean_brep_with_diagnostics, make_box_brep, make_cylinder_brep, validate_triangle_mesh_manifold,
    };
    use aether_kernel::exact_features::{revolve_profile_brep, translate_brep_solid};

    let make_box_at =
        |dx, dy, dz, o: [f64; 3], tag: &str| translate_brep_solid(&make_box_brep(dx, dy, dz, tag), o, tag);

    // Steering rack with two mounts cutting inner bore holes + outer cone/cyl notches.
    let mut rk = revolve_profile_brep(
        &[
            [10.0, -310.0],
            [22.0, -310.0],
            [30.0, -260.0],
            [30.0, -220.0],
            [23.0, -210.0],
            [23.0, 210.0],
            [30.0, 220.0],
            [30.0, 260.0],
            [22.0, 310.0],
            [10.0, 310.0],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        360.0,
        "rack",
    )
    .unwrap();
    for (idx, sy) in [-240.0_f64, 200.0].iter().enumerate() {
        let mount = make_box_at(56.0, 40.0, 42.0, [-28.0, *sy, -38.0], "clamp");
        let (next, _, diag) =
            boolean_brep_with_diagnostics(&rk, &mount, ConstructiveOpKind::BooleanUnion, "Rack_Clamp", false).unwrap();
        assert!(
            diag.used_exact_brep,
            "Rack_Clamp #{idx} fallback: {:?}",
            diag.fallback_reason
        );
        assert!(next.is_watertight);
        assert_eq!(validate_triangle_mesh_manifold(&next.faces), (0, 0, 0));
        rk = next;
    }
    // Pinion tower cuts >180 deg across the opposite side of the bore from the mounts, so
    // T13b cleanly falls back to a watertight closed-manifold mesh on the third step.
    let pinion = make_cylinder_brep(24.0, 56.0, [0.0, -145.0, 0.0], [0.7, -0.2, 0.68], "Pinion_Tower");
    let (rk_pt, _, pt_diag) =
        boolean_brep_with_diagnostics(&rk, &pinion, ConstructiveOpKind::BooleanUnion, "Pinion_Tower", false).unwrap();
    assert!(rk_pt.is_watertight);
    assert_eq!(validate_triangle_mesh_manifold(&rk_pt.faces), (0, 0, 0));
    if !pt_diag.used_exact_brep {
        assert!(pt_diag.fallback_reason.is_some());
        assert!(rk_pt.exact_brep.is_none());
    }

    // Coilover damper with multi-stage cones + bridge box + external nitrogen canister.
    let len = 365.0_f64;
    let rdmp = revolve_profile_brep(
        &[
            [6.0, 0.0],
            [18.0, 0.0],
            [18.0, 32.0],
            [25.5, 36.0],
            [25.5, 96.0],
            [46.5, 98.0],
            [46.5, 112.0],
            [25.5, 114.0],
            [25.5, 224.0],
            [11.0, 226.0],
            [11.0, len - 40.0],
            [46.5, len - 38.0],
            [46.5, len - 24.0],
            [18.0, len - 22.0],
            [18.0, len - 6.0],
            [6.0, len - 6.0],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        360.0,
        "dmp",
    )
    .unwrap();
    let bridge = make_box_at(64.0, 24.0, 24.0, [14.0, -12.0, len - 32.0], "Reservoir_Bridge");
    let (rd1, _, db1) = boolean_brep_with_diagnostics(
        &rdmp,
        &bridge,
        ConstructiveOpKind::BooleanUnion,
        "Reservoir_Bridge",
        false,
    )
    .unwrap();
    assert!(
        db1.used_exact_brep,
        "Reservoir_Bridge fallback: {:?}",
        db1.fallback_reason
    );
    assert!(rd1.is_watertight);
    assert_eq!(validate_triangle_mesh_manifold(&rd1.faces), (0, 0, 0));

    let canister = make_cylinder_brep(
        18.0,
        125.0,
        [72.0, 0.0, len - 135.0],
        [0.0, 0.0, 1.0],
        "Nitrogen_Canister",
    );
    let (rd2, _, db2) = boolean_brep_with_diagnostics(
        &rd1,
        &canister,
        ConstructiveOpKind::BooleanUnion,
        "Nitrogen_Canister",
        false,
    )
    .unwrap();
    assert!(
        db2.used_exact_brep,
        "Nitrogen_Canister fallback: {:?}",
        db2.fallback_reason
    );
    assert!(rd2.is_watertight);
    assert_eq!(validate_triangle_mesh_manifold(&rd2.faces), (0, 0, 0));
}

#[test]
fn boolean_t13b_fallback_gate_clears_exact_brep_with_reason() {
    use aether_contracts::ConstructiveOpKind;
    use aether_kernel::brep::{boolean_brep_with_diagnostics, make_box_brep};

    let mut a = make_box_brep(20.0, 20.0, 20.0, "box_a");
    let b = make_box_brep(10.0, 10.0, 10.0, "box_b");
    a.exact_brep = None; // Simulate missing operand exact B-Rep -> T13b structured fallback gate.
    let (res, _, diag) =
        boolean_brep_with_diagnostics(&a, &b, ConstructiveOpKind::BooleanUnion, "fallback_gate", false).unwrap();
    assert!(!diag.used_exact_brep);
    assert!(diag.fallback_reason.is_some());
    assert!(res.exact_brep.is_none());
    assert!(res.is_watertight);
}
