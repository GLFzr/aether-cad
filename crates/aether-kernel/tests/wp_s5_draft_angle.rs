//! WP-S5 / A01: a draft extrusion must be measured at the **requested** draft angle, and its
//! volume must match the closed-form frustum volume.
//!
//! Two independent verifications run for each requested angle:
//!
//! 1. **Angle (量角)**: the angle between every side wall face and the bottom face is measured from
//!    the B-Rep face normals. For a drafted prism that angle is `90 deg + draft`, so
//!    `draft = |angle(wall, bottom) - 90 deg|`.
//! 2. **Volume (闭式解)**: the cross-section at height fraction `s` is the base rectangle eroded by
//!    `d * s` with `d = H * tan(draft)`, i.e. `(W - 2ds) x (D - 2ds)`, hence
//!    `V = H * (W*D - (W + D)*d + 4*d^2/3)`.
//!
//! Before the fix every polygon vertex was displaced along its corner **bisector** by
//! `draft_offset = H * tan(draft)`, so each wall only moved inward by
//! `draft_offset * sin(theta/2)` — for the 90 deg corners of a rectangle that is
//! `draft_offset / sqrt(2)` — and the measured angle collapsed to `atan(tan(draft)/sqrt(2))`:
//! 1.5 deg measured 1.0607 deg and 2 deg measured 1.4142 deg.

use aether_contracts::GeometryKernelTrait;
use aether_kernel::tessellator::HybridGeometryKernel;

const BASE_W: f64 = 100.0;
const BASE_D: f64 = 80.0;
const HEIGHT: f64 = 50.0;
/// Acceptance bound on the measured wall angle, in degrees. The defect being pinned here is a
/// 0.44 deg (1.5 deg) / 0.59 deg (2 deg) error, so 0.01 deg is a genuine measurement, not a rubber
/// stamp.
const ANGLE_TOL_DEG: f64 = 0.01;
/// Relative volume tolerance, the same 1e-9 the existing analytic volume checks use.
const VOLUME_REL_TOL: f64 = 1e-9;

fn rect_profile() -> Vec<[f64; 2]> {
    vec![[0.0, 0.0], [BASE_W, 0.0], [BASE_W, BASE_D], [0.0, BASE_D]]
}

/// Closed form of the drafted prism volume: `V = H * (W*D - (W + D)*d + 4*d^2/3)`,
/// `d = H * tan(draft)`.
fn closed_form_volume(draft_deg: f64) -> f64 {
    let d = HEIGHT * draft_deg.to_radians().tan();
    HEIGHT * (BASE_W * BASE_D - (BASE_W + BASE_D) * d + 4.0 * d * d / 3.0)
}

fn angle_between_deg(a: [f64; 3], b: [f64; 3]) -> f64 {
    let na = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let nb = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt();
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (na * nb);
    dot.clamp(-1.0, 1.0).acos().to_degrees()
}

/// Measured draft angle of every side wall (in degrees), from the B-Rep face metadata.
///
/// Contract D7.3 gives each face a dense `face_id` scoped to the handle; the wall/bottom faces are
/// separated by their normal, not by the id.
fn measured_wall_draft_deg(kernel: &HybridGeometryKernel, handle: u64) -> Vec<f64> {
    let faces = kernel
        .face_metadata(handle)
        .expect("face_metadata of the drafted solid");
    let bottom = faces
        .iter()
        .find(|f| f.normal[2] < -0.9)
        .expect("the drafted prism must keep its bottom face (normal -Z)");
    let mut drafts: Vec<f64> = faces
        .iter()
        .filter(|f| f.normal[2].abs() < 0.9)
        .map(|f| (angle_between_deg(f.normal, bottom.normal) - 90.0).abs())
        .collect();
    drafts.sort_by(|a, b| a.partial_cmp(b).expect("finite draft angles"));
    drafts
}

fn extrude_drafted(draft_deg: f64) -> (HybridGeometryKernel, u64) {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel
        .extrude_polygon(&rect_profile(), [0.0; 3], [0.0, 0.0, 1.0], HEIGHT, draft_deg, "draft")
        .expect("the analytic kernel must extrude a drafted polygon");
    (kernel, handle)
}

fn assert_measured_draft(draft_deg: f64) {
    let (kernel, handle) = extrude_drafted(draft_deg);
    let measured = measured_wall_draft_deg(&kernel, handle);
    let metrics = kernel
        .solid_metrics(handle)
        .expect("solid_metrics of the drafted solid");
    let expected = closed_form_volume(draft_deg);
    let rel = (metrics.volume_mm3 - expected).abs() / expected;
    // Print the measurements before asserting so a red run still leaves the measured numbers in the
    // log (proven-red evidence).
    println!(
        "WP-S5 draft={draft_deg} deg: measured_wall_draft_deg={measured:?}, volume_mm3={:.9}, \
         closed_form_volume={expected:.9}, rel_error={rel:.3e}",
        metrics.volume_mm3
    );

    assert_eq!(
        measured.len(),
        4,
        "a drafted rectangle has four side walls, got {measured:?}"
    );
    let pre_fix_bug = (draft_deg.to_radians().tan() / std::f64::consts::SQRT_2)
        .atan()
        .to_degrees();
    for (wall, m) in measured.iter().enumerate() {
        assert!(
            (m - draft_deg).abs() <= ANGLE_TOL_DEG,
            "wall {wall}: measured draft {m:.6} deg, requested {draft_deg} deg (tolerance \
             {ANGLE_TOL_DEG} deg); the bisector-inset defect measures {pre_fix_bug:.6} deg"
        );
    }
    assert!(
        rel < VOLUME_REL_TOL,
        "draft {draft_deg} deg volume: actual {:.9}, closed form {expected:.9}, relative error \
         {rel:.3e} >= {VOLUME_REL_TOL:.1e}",
        metrics.volume_mm3
    );
}

#[test]
fn draft_1p5_measured_1p5() {
    assert_measured_draft(1.5);
}

#[test]
fn draft_2_measured_2() {
    assert_measured_draft(2.0);
}

/// `draft = 0` must keep the existing behaviour: a straight prism with the exact box volume and
/// vertical walls (this is the "draft=0 路径保持" half of the WP acceptance).
#[test]
fn draft_zero_keeps_the_straight_prism() {
    let (kernel, handle) = extrude_drafted(0.0);
    let metrics = kernel
        .solid_metrics(handle)
        .expect("solid_metrics of the straight prism");
    assert!(
        metrics.is_watertight,
        "the draft = 0 prism must stay watertight, got volume {}",
        metrics.volume_mm3
    );
    let expected = BASE_W * BASE_D * HEIGHT;
    let rel = (metrics.volume_mm3 - expected).abs() / expected;
    assert!(
        rel < 1e-12,
        "draft = 0 volume: actual {:.9}, expected {expected:.9}, relative error {rel:.3e}",
        metrics.volume_mm3
    );
    let measured = measured_wall_draft_deg(&kernel, handle);
    assert_eq!(
        measured.len(),
        4,
        "a straight rectangle prism has four side walls, got {measured:?}"
    );
    for (wall, m) in measured.iter().enumerate() {
        assert!(
            *m <= 1e-9,
            "wall {wall} must be vertical for draft = 0, measured {m:.3e} deg"
        );
    }
    println!(
        "WP-S5 draft=0 deg: volume_mm3={:.9}, measured_wall_draft_deg={measured:?}",
        metrics.volume_mm3
    );
}
