//! WP-K9 (review round 1, suggestion S2): `AutoKernel` routing tests for the two tolerance members.
//!
//! `AutoKernel` is the product kernel in the OCCT build; the two new contract members must follow
//! the **handle's** owning backend (contract D16 R1), never a build-wide switch, and they must not
//! create a bridge or a `FallbackRecord` (they do not exchange geometry).
//!
//! * an analytic-owned box reports the analytic default (`1e-9`, `analytic_exact`);
//! * an OCCT-owned body (a sphere is OCCT-first, contract D18 product routing) reports
//!   `1e-7` / `occt_default` with the per-entity-unavailable note;
//! * an unknown handle is `Err` on both members;
//! * sewing an analytic handle stays on the analytic backend and keeps its per-gap accounting
//!   (`accounting = "complete"`), i.e. the routing did not silently hand it to OCCT.

#![cfg(feature = "occt")]

use aether_contracts::GeometryKernelTrait;
use aether_contracts::ToleranceSourceContract;
use aether_kernel::auto_kernel::{AutoKernel, BackendKind};

#[test]
fn auto_kernel_tolerance_report_follows_the_handle_owner() {
    let kernel = AutoKernel::new();

    // Analytic-owned: the box primitive is analytic-first (contract D16 #1).
    let analytics = kernel.create_box(100.0, 80.0, 50.0, "k9_box").expect("box");
    assert_eq!(kernel.backend_of(analytics), Some(BackendKind::Analytic));
    let report = kernel.tolerance_report(analytics).expect("analytic report");
    report.validate().expect("contract D20.1");
    assert_eq!(report.tolerance_source, ToleranceSourceContract::AnalyticExact);
    assert_eq!(report.solid_tolerance_mm, 1e-9);
    assert!(
        report.note.is_none(),
        "the analytic report is complete, so it carries no note"
    );

    // OCCT-owned: a sphere is OCCT-first in the product build (contract D18 routing).
    let occt = kernel.sphere_solid(10.0, [0.0, 0.0, 0.0], "k9_sphere").expect("sphere");
    assert_eq!(
        kernel.backend_of(occt),
        Some(BackendKind::Occt),
        "a surface primitive must be OCCT-owned in the product kernel"
    );
    let occt_report = kernel.tolerance_report(occt).expect("occt report");
    occt_report.validate().expect("contract D20.1");
    assert_eq!(occt_report.tolerance_source, ToleranceSourceContract::OcctDefault);
    assert_eq!(occt_report.solid_tolerance_mm, 1e-7);
    assert!(
        occt_report.note.is_some(),
        "the OCCT report must state the per-entity limitation"
    );

    // The routing must not have produced a bridge/fallback record: neither member exchanges geometry.
    assert!(
        kernel.fallbacks().is_empty(),
        "tolerance_report must not write a FallbackRecord, got {:?}",
        kernel.fallbacks()
    );

    // Unknown handle: refused, never answered with a backend default.
    assert!(kernel.tolerance_report(9_999).is_err());
}

#[test]
fn auto_kernel_sew_stays_on_the_owner_and_keeps_its_accounting() {
    let kernel = AutoKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "k9_sew_box").expect("box");
    assert_eq!(kernel.backend_of(handle), Some(BackendKind::Analytic));

    let (sewn, report) = kernel.sew_solid(handle, 1e-6).expect("analytic sew");
    report.validate().expect("contract D20.3");
    assert_eq!(
        report.backend, "analytic",
        "an analytic handle must be sewn analytically (R1)"
    );
    assert_eq!(
        report.accounting, "complete",
        "the analytic backend measures every gap, so its accounting must be `complete`"
    );
    assert_ne!(sewn, handle, "sew_solid must return a new AutoKernel handle");
    assert_eq!(kernel.backend_of(sewn), Some(BackendKind::Analytic));
    assert!(
        kernel.fallbacks().is_empty(),
        "sewing must not produce a fallback record, got {:?}",
        kernel.fallbacks()
    );

    // OCCT-owned body: the sew request must be routed to OCCT, whose accounting is honestly
    // unavailable. A closed frustum is used (3 faces with boundary edges) because OCCT's sewing
    // operator needs boundary edges: a single-face closed body (sphere/torus) has none, and OCCT
    // answers "1 faces do not form exactly one closed shell … result contains no shell" (which the
    // direct OcctKernel test records as a real refusal, not as success).
    let frustum = kernel
        .cone_solid(10.0, 5.0, 20.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "k9_sew_cone")
        .expect("frustum cone");
    assert_eq!(kernel.backend_of(frustum), Some(BackendKind::Occt));
    let (_, occt_report) = kernel
        .sew_solid(frustum, 1e-6)
        .expect("OCCT sew of a closed frustum must succeed");
    occt_report.validate().expect("contract D20.3");
    assert_eq!(occt_report.backend, "occt");
    assert!(
        occt_report.accounting.starts_with("unavailable:"),
        "the OCCT routing must keep the honest accounting marker, got: {}",
        occt_report.accounting
    );

    // Unknown handle is refused.
    assert!(kernel.sew_solid(9_999, 1e-6).is_err());
}
