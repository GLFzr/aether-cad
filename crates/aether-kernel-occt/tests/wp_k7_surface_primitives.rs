//! WP-K7 (OCCT backend half): closed analytic surface primitives built through
//! `BRepPrimAPI_MakeSphere` / `MakeCone` / `MakeTorus` (contract v3.5 D18).
//!
//! These witnesses exercise the OCCT backend directly (the kernel-level test drives it through
//! `AutoKernel`): the volumes must match the same closed forms the analytic backend uses, the STEP
//! export must name the analytic surface entity, and illegal parameters must be refused before
//! they reach OCCT (a negative radius / self-intersecting torus would otherwise abort the process
//! through the FFI boundary).
#![cfg(feature = "occt")]

use aether_contracts::GeometryKernelTrait;
use aether_kernel_occt::OcctKernel;

const REL: f64 = 1e-6;

fn assert_rel(actual: f64, expected: f64, tol: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let rel = (actual - expected).abs() / scale;
    assert!(
        rel <= tol,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, rel={rel:.3e} > {tol:.1e}"
    );
}

fn sphere_volume(r: f64) -> f64 {
    4.0 / 3.0 * std::f64::consts::PI * r * r * r
}
fn cone_volume(r1: f64, r2: f64, h: f64) -> f64 {
    std::f64::consts::PI * h * (r1 * r1 + r1 * r2 + r2 * r2) / 3.0
}
fn torus_volume(major: f64, minor: f64) -> f64 {
    2.0 * std::f64::consts::PI * std::f64::consts::PI * major * minor * minor
}

#[test]
fn occt_surface_primitive_volumes_match_closed_form() {
    let kernel = OcctKernel::new();
    let axis = [0.0, 0.0, 1.0];

    for (radius, center) in [
        (1.0, [0.0, 0.0, 0.0]),
        (12.5, [3.0, -4.0, 5.0]),
        (30.0, [0.0, 0.0, 0.0]),
        (100.0, [120.0, -80.0, 42.0]),
    ] {
        let handle = kernel
            .sphere_solid(radius, center, "sphere")
            .unwrap_or_else(|e| panic!("OCCT sphere r={radius}: {e}"));
        let metrics = kernel.solid_metrics(handle).expect("occt sphere metrics");
        assert_rel(
            metrics.volume_mm3,
            sphere_volume(radius),
            REL,
            &format!("OCCT sphere volume r={radius}"),
        );
        // BRepPrimAPI_MakeSphere builds the ball at the origin; the handle must be translated.
        for (axis, (actual, expected)) in metrics.centroid_mm.iter().zip(center.iter()).enumerate() {
            let centroid_error = (actual - expected).abs();
            assert!(
                centroid_error <= REL * radius.max(1.0),
                "OCCT sphere centroid[{axis}]: |{actual:.15e} - {expected:.15e}| = {centroid_error:.3e} > {REL:.1e}*R"
            );
        }
    }

    for (r1, r2, h) in [(20.0, 12.0, 50.0), (20.0, 0.0, 50.0), (5.0, 25.0, 8.0)] {
        let handle = kernel
            .cone_solid(r1, r2, h, [0.0, 0.0, 0.0], axis, "cone")
            .unwrap_or_else(|e| panic!("OCCT cone r1={r1} r2={r2}: {e}"));
        let metrics = kernel.solid_metrics(handle).expect("occt cone metrics");
        assert_rel(
            metrics.volume_mm3,
            cone_volume(r1, r2, h),
            REL,
            &format!("OCCT cone volume r1={r1} r2={r2} h={h}"),
        );
    }

    for (major, minor) in [(40.0, 10.0), (25.0, 2.5), (100.0, 40.0)] {
        let handle = kernel
            .torus_solid(major, minor, [0.0, 0.0, 0.0], axis, "torus")
            .unwrap_or_else(|e| panic!("OCCT torus R={major} r={minor}: {e}"));
        let metrics = kernel.solid_metrics(handle).expect("occt torus metrics");
        assert_rel(
            metrics.volume_mm3,
            torus_volume(major, minor),
            REL,
            &format!("OCCT torus volume R={major} r={minor}"),
        );
    }
}

#[test]
fn occt_cone_torus_step_is_analytic() {
    let kernel = OcctKernel::new();
    let axis = [1.0, 0.0, 0.0]; // deliberately not +Z: exercises the frame rotation
    let cone = kernel
        .cone_solid(20.0, 12.0, 50.0, [0.0, 0.0, 0.0], axis, "cone")
        .expect("OCCT cone");
    let torus = kernel
        .torus_solid(40.0, 10.0, [0.0, 0.0, 0.0], axis, "torus")
        .expect("OCCT torus");
    for (name, handle, token, expected) in [
        ("cone", cone, "CONICAL_SURFACE", cone_volume(20.0, 12.0, 50.0)),
        ("torus", torus, "TOROIDAL_SURFACE", torus_volume(40.0, 10.0)),
    ] {
        let text = String::from_utf8(kernel.write_step(handle).expect("OCCT STEP")).expect("STEP is ASCII");
        assert!(
            text.contains(token),
            "OCCT {name} STEP must encode the analytic {token} entity, got {} bytes",
            text.len()
        );
        assert!(
            !text.contains("FACETED_BREP"),
            "OCCT {name} STEP must be a surface B-Rep, not a FACETED_BREP"
        );
        assert!(
            text.contains("AP242") || text.contains("AUTOMOTIVE_DESIGN"),
            "OCCT {name} STEP must declare a known schema"
        );
        // The volume survives the STEP export (read back through the same OCCT backend).
        let reread = kernel.read_step(&text.clone().into_bytes()).expect("OCCT STEP reread");
        assert_rel(
            kernel.solid_metrics(reread).expect("reread metrics").volume_mm3,
            expected,
            REL,
            &format!("OCCT {name} STEP roundtrip volume"),
        );
    }
}

#[test]
fn occt_surface_primitives_reject_illegal_parameters() {
    let kernel = OcctKernel::new();
    let axis = [0.0, 0.0, 1.0];
    // Every one of these would abort the process or build a non-solid if it reached OCCT.
    let cases: [(&str, Result<u64, String>); 16] = [
        ("sphere r=0", kernel.sphere_solid(0.0, [0.0; 3], "s")),
        ("sphere r<0", kernel.sphere_solid(-3.0, [0.0; 3], "s")),
        ("sphere r=NaN", kernel.sphere_solid(f64::NAN, [0.0; 3], "s")),
        (
            "sphere center=inf",
            kernel.sphere_solid(5.0, [f64::INFINITY, 0.0, 0.0], "s"),
        ),
        ("cone r1=0", kernel.cone_solid(0.0, 5.0, 10.0, [0.0; 3], axis, "c")),
        ("cone r1<0", kernel.cone_solid(-1.0, 5.0, 10.0, [0.0; 3], axis, "c")),
        ("cone r2<0", kernel.cone_solid(5.0, -1.0, 10.0, [0.0; 3], axis, "c")),
        ("cone h=0", kernel.cone_solid(5.0, 5.0, 0.0, [0.0; 3], axis, "c")),
        ("cone h<0", kernel.cone_solid(5.0, 5.0, -10.0, [0.0; 3], axis, "c")),
        ("torus R=0", kernel.torus_solid(0.0, 1.0, [0.0; 3], axis, "t")),
        ("torus r=0", kernel.torus_solid(10.0, 0.0, [0.0; 3], axis, "t")),
        ("torus r>=R", kernel.torus_solid(10.0, 12.0, [0.0; 3], axis, "t")),
        (
            "cone zero axis",
            kernel.cone_solid(5.0, 5.0, 10.0, [0.0; 3], [0.0, 0.0, 0.0], "c"),
        ),
        (
            "cone NaN axis",
            kernel.cone_solid(5.0, 5.0, 10.0, [0.0; 3], [f64::NAN, 0.0, 1.0], "c"),
        ),
        (
            "torus zero axis",
            kernel.torus_solid(10.0, 2.0, [0.0; 3], [0.0, 0.0, 0.0], "t"),
        ),
        (
            "torus tiny axis",
            kernel.torus_solid(10.0, 2.0, [0.0; 3], [1e-15, 0.0, 0.0], "t"),
        ),
    ];
    for (what, result) in cases {
        let err = result.expect_err(&format!("{what} must be refused before OCCT"));
        assert!(
            !err.is_empty() && !err.contains("built without occt"),
            "{what}: refusal must be a validation reason, got: {err}"
        );
    }
}
