//! WP-I8 analytic-build honesty checks (contract v3.7 D20).
//!
//! This target deliberately has **no** `cfg(feature = "occt")` gate: it runs in both the product
//! (OCCT) build and the `--no-default-features` analytic build, and pins the two claims that must
//! hold in both:
//!
//! 1. The analytic backend (`HybridGeometryKernel`, no OCCT link) **refuses** `involute_gear_solid`,
//!    `helical_solid` and `metric_thread_solid` with an explicit `unsupported` error. It must never
//!    fall back to the faceted `mechanical_features` demo gear or to a plain cylinder — that is the
//!    "拒绝成折面替身" LIE this WP exists to remove (register S3, contract D17 #3).
//! 2. The historical faceted gear demo (`mechanical_features::involute_gear_brep`, four samples per
//!    flank and planar lands) is **not** the criterion: its volume misses the definition-level
//!    closed form by far more than 1e-6, so it could never masquerade as the true involute body.

use aether_contracts::{GeometryKernelTrait, HelicalSweepSpec, InvoluteGearSpec, MetricThreadSpec};
use aether_kernel::tessellator::HybridGeometryKernel;

/// The S3 criterion tolerance.
const REL_CRITERION: f64 = 1e-6;

fn assert_rel(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs().max(1.0);
    assert!(
        relative <= tolerance,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, relative={relative:.3e} > {tolerance:.1e}"
    );
}

/// Definition-level closed form of the gear cross-section area (see the contract text on
/// [`InvoluteGearSpec`]): full root disk plus one tooth region per tooth above it.
fn gear_definition_area(module_mm: f64, teeth: u32, pressure_angle_deg: f64, face_width_mm: f64) -> f64 {
    let alpha = pressure_angle_deg.to_radians();
    let pitch_radius = 0.5 * module_mm * f64::from(teeth);
    let base_radius = pitch_radius * alpha.cos();
    let tip_radius = pitch_radius + module_mm;
    let root_radius = pitch_radius - 1.25 * module_mm;
    let psi_pitch = std::f64::consts::FRAC_PI_4 / (0.5 * f64::from(teeth));
    let inv_alpha = alpha.tan() - alpha;
    let psi_base = psi_pitch + inv_alpha;
    let i_of = |r: f64| {
        if r <= base_radius {
            0.0
        } else {
            (r * r - base_radius * base_radius).powf(1.5) / (3.0 * base_radius)
        }
    };
    let theta_tip = {
        let alpha_r = (base_radius / tip_radius).acos();
        psi_base - (alpha_r.tan() - alpha_r)
    };
    let (r0, theta0) = if root_radius > base_radius {
        let alpha_r = (base_radius / root_radius).acos();
        (root_radius, psi_base - (alpha_r.tan() - alpha_r))
    } else {
        (base_radius, psi_base)
    };
    let tooth_above_root = tip_radius * tip_radius * theta_tip + i_of(tip_radius) - i_of(r0)
        - root_radius * root_radius * theta0;
    let area = std::f64::consts::PI * root_radius * root_radius
        + f64::from(teeth) * tooth_above_root;
    area * face_width_mm
}

#[test]
fn analytic_backend_refuses_true_geometry_explicitly() {
    let analytic = HybridGeometryKernel::new();

    let gear = InvoluteGearSpec::standard(2.0, 20, 10.0);
    let error = analytic
        .involute_gear_solid(&gear, "analytic_gear")
        .expect_err("the analytic backend has no true involute representation and must refuse");
    assert!(
        error.contains("unsupported by this kernel") && error.contains("D20"),
        "the analytic refusal must be explicit and tagged with the contract clause, got: {error}"
    );

    let helix = HelicalSweepSpec {
        coil_radius_mm: 20.0,
        profile_radius_mm: 3.0,
        profile_segments: 96,
        pitch_mm: 10.0,
        turns: 3.0,
        right_hand: true,
    };
    let error = analytic
        .helical_solid(&helix, "analytic_helix")
        .expect_err("the analytic backend must refuse a helical sweep");
    assert!(
        error.contains("unsupported by this kernel") && error.contains("D20"),
        "the analytic helix refusal must be explicit, got: {error}"
    );

    let thread = MetricThreadSpec::right_hand(8.0, 1.25, 5.0);
    let error = analytic
        .metric_thread_solid(&thread, "analytic_thread")
        .expect_err("the analytic backend must refuse a thread rather than return a plain cylinder");
    assert!(
        error.contains("unsupported by this kernel") && error.contains("D20"),
        "the analytic thread refusal must be explicit, got: {error}"
    );
}

#[test]
fn historical_faceted_gear_demo_is_not_the_criterion() {
    let truth = gear_definition_area(2.0, 20, 20.0, 10.0);
    let demo = aether_kernel::mechanical_features::involute_gear_brep(2.0, 20, 20.0, 10.0, 0.0, 0.0, "faceted_demo")
        .expect("the historical faceted demo gear builds");
    let relative = (demo.volume_mm3 - truth).abs() / truth;
    println!(
        "historical faceted demo: volume={:.6} closed form={:.6} rel={:.3e}",
        demo.volume_mm3, truth, relative
    );
    assert!(
        relative > REL_CRITERION,
        "the faceted demo must not satisfy the true-geometry criterion; measured relative \
         deviation {relative:.3e}"
    );
    // The demo body is planar-only: it is exactly the "折面近似" the criterion rejects.
    assert!(
        demo.faces
            .iter()
            .all(|face| matches!(face.surface, aether_kernel::brep::AnalyticalSurface::Plane { .. })),
        "the historical demo gear must be planar-only (a faceted approximation)"
    );

    // Sanity: the definition-level closed form is itself in the right ballpark for the pitch disk
    // (the tooth spaces remove a modest fraction of the tip disk).
    let tip_disk = std::f64::consts::PI * 22.0_f64.powi(2) * 10.0;
    assert!(
        truth > 0.5 * tip_disk && truth < tip_disk,
        "the gear volume ({truth}) must sit between half and all of the tip disk ({tip_disk})"
    );
    assert_rel(truth, truth, 0.0, "closed form is finite");
}
