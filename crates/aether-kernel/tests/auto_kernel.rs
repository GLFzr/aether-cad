#![cfg(feature = "occt")]
//! `AutoKernel` routing matrix, handle namespace, one-way bridge and fallback records.
//!
//! Contract D16 is the specification these tests pin down. The two most important properties are:
//!
//! 1. **Routing direction is not "try analytic first".** `apply_fillet` / `apply_chamfer` /
//!    `apply_shell` must go to OCCT first (contract D16 #11–#13) and `create_box` /
//!    `create_cylinder` must go to the analytic backend first (#1–#2). A clean fillet has to
//!    produce a **true arc** (volume `400000 - 618.0532894154`) with an **empty** fallback log,
//!    which is what [`fillet_goes_to_occt_first`] asserts: without that test a delivery that still
//!    ships the analytic 2-facet "fillet" would stay green.
//! 2. **Ownership beats capability** (R1/R2). Once a handle belongs to OCCT, later operations on
//!    it run on OCCT and a failure is a failure — never a bridge back to the analytic backend
//!    (contract D9: the bridge is one-way).
//!
//! Every test prints its measured values; they are recorded in `docs/evidence/T5.log`.
use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, SourceSpanContract,
    TopologyDomain,
};
use aether_kernel::auto_kernel::{AutoKernel, BackendKind, FallbackReason};
use aether_kernel::tessellator::HybridGeometryKernel;

/// Volume removed by a true rolling-ball fillet of radius 6 on one 80 mm long edge:
/// `L * (r^2 - pi*r^2/4) = 80 * (36 - 9*pi) = 618.0532894154...` mm^3 (same formula as the
/// OCCT backend's own `tests/fatal_defects.rs` and `tests/mesh_metadata.rs`).
const FILLET_REMOVED_MM3: f64 = 618.053_289_415_403_4;
/// `100 x 80 x 50` box volume.
const BOX_VOLUME_MM3: f64 = 400_000.0;
/// Volume of the box above after one 80 mm edge is filleted with r = 6 (measured value of the
/// OCCT true-arc fillet, T3 evidence `docs/evidence/T3.log`).
const FILLETED_BOX_VOLUME_MM3: f64 = BOX_VOLUME_MM3 - FILLET_REMOVED_MM3;

fn assert_rel(actual: f64, expected: f64, rel_tol: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs();
    assert!(
        relative < rel_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} >= {rel_tol:.1e}"
    );
}

/// The `L` mm top edge of a plate that runs along +Y at `x = 0, z = top`: `EdgeParallel` keeps the
/// Y-parallel edges and the 10 mm sphere around its midpoint keeps exactly one (the nearest other
/// Y-parallel edge is at least 40 mm away on every fixture used here).
fn top_edge_along_y(midpoint: [f64; 3]) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: midpoint,
                radius_mm: 10.0,
            },
        ]),
    }
}

#[test]
fn auto_kernel_is_send_and_sync() {
    // `GeometryKernelTrait: Send + Sync`; `AutoKernel` stores `!Sync` OCCT solids behind a
    // `Mutex`, so this must hold for the product path to be usable from the MCP server.
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<AutoKernel>();
}

#[test]
fn clean_box_goes_through_the_analytic_path_without_fallback() {
    // Contract D16 #1: create_box is analytic-first, and a plain box must not touch OCCT.
    let kernel = AutoKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    assert_eq!(
        kernel.backend_of(handle),
        Some(BackendKind::Analytic),
        "create_box must be owned by the analytic backend (contract D16 #1)"
    );
    let metrics = kernel.solid_metrics(handle).unwrap();
    assert_rel(metrics.volume_mm3, BOX_VOLUME_MM3, 1e-12, "analytic box volume");
    assert_rel(metrics.surface_area_mm2, 34_000.0, 1e-12, "analytic box area");
    assert!(
        metrics.inertia_world_origin_unit_density.is_none(),
        "the analytic backend does not integrate inertia; `None` means unavailable (contract D5)"
    );
    assert!(
        kernel.fallbacks().is_empty(),
        "a plain analytic box must not produce a fallback record: {:?}",
        kernel.fallbacks()
    );
    println!("T5 clean_box volume={:.9}", metrics.volume_mm3);
}

#[test]
fn fillet_goes_to_occt_first() {
    // Contract D16 #11: apply_fillet is OCCT-first. The plate side length is 80 mm, radius 6 mm.
    let kernel = AutoKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let selector = top_edge_along_y([0.0, 40.0, 50.0]);
    let selected = kernel.query_selector(base, &selector).unwrap();
    assert_eq!(
        selected.len(),
        1,
        "the fixture selector must resolve to exactly one edge, got {selected:?}"
    );

    let (filleted, warning) = kernel.apply_fillet(base, &selector, 6.0, "fillet-r6").unwrap();
    assert!(
        warning.is_none(),
        "OCCT never self-heals, so a successful OCCT fillet carries no warning (contract D15.1), got {warning:?}"
    );
    assert_ne!(filleted, base, "apply_fillet must return a new AutoKernel handle");
    assert_eq!(
        kernel.backend_of(filleted),
        Some(BackendKind::Occt),
        "the true-arc fillet result must be owned by OCCT (contract D16 #11)"
    );

    let metrics = kernel.solid_metrics(filleted).unwrap();
    // A true rolling-ball fillet removes 80 * (36 - 9*pi) mm^3; the analytic kernel's 2-facet
    // prism approximation would NOT match this number (it removes a different volume and leaves a
    // faceted surface), which is exactly the regression this assertion exists for.
    assert_rel(
        metrics.volume_mm3,
        FILLETED_BOX_VOLUME_MM3,
        1e-6,
        "OCCT true-arc fillet volume (contract D16 #11)",
    );
    // The OCCT backend provides the full inertia tensor (contract D16 #16).
    assert!(
        metrics.inertia_world_origin_unit_density.is_some(),
        "OCCT solids must report inertia (contract D5/D16 #16)"
    );
    assert!(
        kernel.fallbacks().is_empty(),
        "a clean OCCT fillet is the primary route, not a fallback: {:?}",
        kernel.fallbacks()
    );
    println!(
        "T5 fillet_goes_to_occt_first: volume={:.9} removed={:.12}",
        metrics.volume_mm3,
        BOX_VOLUME_MM3 - metrics.volume_mm3
    );
}

#[test]
fn fillet_falls_back_to_analytic_self_healing_when_occt_errors() {
    // Contract D15.3 fixture: 100 x 100 x 50 plate, r = 60. OCCT returns Err(Fillet) because the
    // radius exceeds the 50 mm plate thickness; the analytic backend self-heals with the ×0.98
    // factor. Contract D15.3 predicted fallback_value_mm ≈ 48 (the max safe value is ≈ 49).
    let kernel = AutoKernel::new();
    let base = kernel.create_box(100.0, 100.0, 50.0, "plate").unwrap();
    let selector = top_edge_along_y([0.0, 50.0, 50.0]);

    let (healed, warning) = kernel
        .apply_fillet(base, &selector, 60.0, "fillet-r60")
        .expect("the analytic self-healing fallback must succeed (contract D15.2)");
    let warning = warning.expect("an analytic self-healing fillet must return Some(warning) (contract D15.2)");
    assert_eq!(
        kernel.backend_of(healed),
        Some(BackendKind::Analytic),
        "the self-healing fallback result belongs to the analytic backend (R2)"
    );

    println!(
        "T5 fillet_r60 fallback: requested_value_mm={:.12} fallback_value_mm={:.12} reason={}",
        warning.requested_value_mm, warning.fallback_value_mm, warning.reason
    );
    println!("T5 fillet_r60 suggested_code_patch={}", warning.suggested_code_patch);

    // Contract D15.3: the predicted value is 48.02 (max safe 49 × the ×0.98 self-healing factor).
    // The contract says to revisit it if the measurement is more than 5% away.
    let contract_prediction = 48.02;
    let deviation = (warning.fallback_value_mm - contract_prediction).abs();
    assert!(
        deviation < contract_prediction * 0.05,
        "the self-healing fallback radius must be within 5% of the contract-D15.3 prediction 48.02, \
         measured {:.12} (deviation {deviation:.6})",
        warning.fallback_value_mm
    );

    let records = kernel.fallbacks();
    assert_eq!(
        records.len(),
        1,
        "exactly one OCCT -> analytic fallback must be recorded, got {records:?}"
    );
    let record = &records[0];
    assert_eq!(record.feature, "apply_fillet");
    assert_eq!(record.from_backend, BackendKind::Occt);
    assert_eq!(record.to_backend, BackendKind::Analytic);
    match &record.reason {
        FallbackReason::BackendError(message) => {
            println!("T5 fillet_r60 OCCT error = {message}");
            assert!(
                message.contains("Fillet"),
                "the recorded OCCT error must name the Fillet variant (contract D12), got: {message}"
            );
        }
        other => panic!("the fallback reason must be BackendError, got {other:?}"),
    }

    let volume = kernel.solid_metrics(healed).unwrap().volume_mm3;
    assert!(
        volume < 500_000.0 && volume > 400_000.0,
        "a ≈48 mm self-healed fillet must remove real material from the 500000 mm^3 plate, got {volume}"
    );
    println!("T5 fillet_r60 healed volume={volume:.9}");
}

#[test]
fn mixed_handles_route_by_ownership() {
    // Contract D16 R1 + inference 2: box (analytic) -> fillet (OCCT) -> boolean (OCCT, because an
    // OCCT operand is involved). The analytic cylinder operand is bridged to OCCT; the reverse
    // direction (OCCT -> analytic) must never be recorded (R2).
    let kernel = AutoKernel::new();
    let box_handle = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    assert_eq!(kernel.backend_of(box_handle), Some(BackendKind::Analytic));

    let selector = top_edge_along_y([0.0, 40.0, 50.0]);
    let (filleted, warning) = kernel.apply_fillet(box_handle, &selector, 6.0, "fillet-r6").unwrap();
    assert!(warning.is_none(), "the OCCT fillet must not self-heal, got {warning:?}");
    assert_eq!(kernel.backend_of(filleted), Some(BackendKind::Occt));

    // The cylinder is fully inside the filleted box (z = 5..45), so uniting it adds no volume.
    let bore = kernel
        .create_cylinder(5.0, 40.0, [50.0, 40.0, 5.0], [0.0, 0.0, 1.0], "bore")
        .unwrap();
    assert_eq!(kernel.backend_of(bore), Some(BackendKind::Analytic));

    let united = kernel
        .boolean_op(filleted, bore, ConstructiveOpKind::BooleanUnion, "union-bore")
        .expect("the mixed-handle union must run on OCCT (R1)");
    assert_eq!(
        kernel.backend_of(united),
        Some(BackendKind::Occt),
        "an operation with an OCCT operand must stay on OCCT (R1)"
    );
    let volume = kernel.solid_metrics(united).unwrap().volume_mm3;
    assert_rel(
        volume,
        FILLETED_BOX_VOLUME_MM3,
        1e-6,
        "union with a fully contained cylinder leaves the filleted box volume",
    );

    let records = kernel.fallbacks();
    assert!(
        !records
            .iter()
            .any(|r| r.from_backend == BackendKind::Occt && r.to_backend == BackendKind::Analytic),
        "R2 forbids OCCT -> analytic records, got {records:?}"
    );
    // R3: the analytic operand really was transferred to OCCT for this operation, and the matrix's
    // primary backend for boolean_op is the analytic one, so the transfer is recorded.
    assert!(
        records.iter().any(|r| r.feature == "boolean_op"
            && r.from_backend == BackendKind::Analytic
            && r.to_backend == BackendKind::Occt),
        "the analytic cylinder was bridged to OCCT for the boolean; R3 requires a record: {records:?}"
    );
    println!(
        "T5 mixed_handles union volume={volume:.9} records={} (directions: {:?})",
        records.len(),
        records
            .iter()
            .map(|r| (r.feature.as_str(), r.from_backend, r.to_backend))
            .collect::<Vec<_>>()
    );
}

#[test]
fn chamfer_does_not_fall_back_to_silent_clamping() {
    // Contract D15.4: the analytic chamfer silently clamps an over-large distance (`min(max_safe *
    // 0.95)`) and its `Result<u64, String>` has no warning channel, so falling back to it would be
    // a silent degradation. OCCT's Err must therefore be returned untouched.
    let kernel = AutoKernel::new();
    let base = kernel.create_box(100.0, 100.0, 50.0, "plate").unwrap();
    let selector = top_edge_along_y([0.0, 50.0, 50.0]);

    let result = kernel.apply_chamfer(base, &selector, 60.0, "chamfer-60");
    match result {
        Ok(handle) => panic!(
            "a 60 mm chamfer on a 50 mm plate must be an Err, got handle {handle} with volume {:?} \
             (contract D16 #12 / D15.4)",
            kernel.solid_metrics(handle).map(|m| m.volume_mm3)
        ),
        Err(message) => {
            println!("T5 chamfer_60 error = {message}");
            assert!(
                message.contains("Chamfer"),
                "the OCCT chamfer error must name the Chamfer variant (contract D12), got: {message}"
            );
        }
    }
    assert!(
        kernel.fallbacks().is_empty(),
        "no fallback happens when the OCCT chamfer fails (D15.4), got {:?}",
        kernel.fallbacks()
    );
}

#[test]
fn duplicate_union_returns_the_base_and_records_nothing() {
    // Contract D3.3 two-layer split: AutoKernel de-duplicates before OCCT sees the operands and
    // returns the base geometry; the `OcctKernel` "duplicate solids" Err is only the fallback layer.
    let kernel = AutoKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();

    let united = kernel
        .boolean_op(handle, handle, ConstructiveOpKind::BooleanUnion, "union-self")
        .expect("union(a, a) must not be an error (contract D3.3)");
    let volume = kernel.solid_metrics(united).unwrap().volume_mm3;
    assert_rel(volume, BOX_VOLUME_MM3, 1e-9, "union(a, a) volume is the base volume");
    assert!(
        kernel.fallbacks().is_empty(),
        "de-duplication is not a fallback, got {:?}",
        kernel.fallbacks()
    );
    println!(
        "T5 duplicate_union volume={volume:.9} backend={:?}",
        kernel.backend_of(united)
    );
}

#[test]
fn the_bridge_preserves_volume_within_1e_9() {
    // Contract D16 R3: the analytic -> OCCT bridge (STEP text) must preserve volume to 1e-9.
    // Fixture: analytic box with a 40 x 20 rectangular tunnel along Y (analytic exact boolean),
    // then an OCCT true-arc fillet on an untouched 80 mm top edge, which forces the bridge.
    //
    // Why this hole shape: the tunnel does not reach the top face, so the 80 mm top edge stays one
    // whole edge after the boolean and after the STEP bridge. A through pocket that opens onto the
    // top face splits that edge at the pocket's projected corners (measured: 30 mm + 50 mm
    // segments), and a cylindrical bore adds closed circular rim edges (non-straight, so they are
    // excluded from `EdgeParallel` under contract D7.7/v3, but they change the edge set) — both
    // would test the selector instead of the bridge.
    let kernel = AutoKernel::new();
    let box_handle = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let tunnel_tool = kernel.create_box(40.0, 90.0, 20.0, "tunnel-tool").unwrap();
    let tunnel_tool = kernel
        .translate_solid(tunnel_tool, [30.0, -5.0, 20.0], "tunnel-tool-placed")
        .unwrap();
    let holed = kernel
        .boolean_op(
            box_handle,
            tunnel_tool,
            ConstructiveOpKind::BooleanSubtract,
            "box-tunnel",
        )
        .expect("the analytic exact boolean of a box and a through tunnel must succeed");
    assert_eq!(
        kernel.backend_of(holed),
        Some(BackendKind::Analytic),
        "the exact analytic boolean result must keep an exact B-Rep (no degradation)"
    );
    let analytic_volume = kernel.solid_metrics(holed).unwrap().volume_mm3;
    // Analytic value: 100*80*50 - 40*20*80 = 336000 mm^3.
    assert_rel(
        analytic_volume,
        BOX_VOLUME_MM3 - 40.0 * 20.0 * 80.0,
        1e-9,
        "analytic box-with-tunnel volume",
    );

    let selector = top_edge_along_y([0.0, 40.0, 50.0]);
    let (filleted, warning) = kernel
        .apply_fillet(holed, &selector, 6.0, "fillet-after-bridge")
        .unwrap();
    assert!(warning.is_none(), "OCCT must not self-heal, got {warning:?}");
    assert_eq!(
        kernel.backend_of(filleted),
        Some(BackendKind::Occt),
        "the fillet result is an OCCT solid (the analytic solid was bridged first)"
    );

    let occt_volume = kernel.solid_metrics(filleted).unwrap().volume_mm3;
    let expected = analytic_volume - FILLET_REMOVED_MM3;
    let relative = (occt_volume - expected).abs() / expected.abs();
    println!(
        "T5 bridge: analytic_volume={analytic_volume:.12} occt_volume={occt_volume:.12} \
         expected={expected:.12} volume_rel_err={relative:.3e}"
    );
    // The OCCT fillet removal itself is analytically exact (T3 measured 618.053289415349 against
    // the closed form), so the residual is dominated by the STEP bridge. Contract D9/R3 requires
    // the bridge to stay within 1e-9 relative volume error.
    assert!(
        relative < 1e-9,
        "the analytic -> OCCT bridge must preserve volume within 1e-9 relative, got {relative:.3e}"
    );
}

#[test]
fn handles_never_collide_across_backends() {
    // Contract D10 / PLAN_REVIEW_2 S3: both backends allocate handles from 1, so `AutoKernel` must
    // be the only handle allocator. A collision would make `solid_metrics` silently answer for the
    // wrong solid.
    let kernel = AutoKernel::new();
    let analytic = kernel.create_box(10.0, 10.0, 10.0, "small-box").unwrap();
    assert_eq!(kernel.backend_of(analytic), Some(BackendKind::Analytic));

    // Produce a genuine OCCT-owned handle: an OCCT-written STEP round-trips through the OCCT
    // reader (the analytic parser cannot read cadrum's PCURVE payload, contract D9).
    let box_handle = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let selector = top_edge_along_y([0.0, 40.0, 50.0]);
    let (filleted, _warning) = kernel.apply_fillet(box_handle, &selector, 6.0, "fillet-r6").unwrap();
    let step_bytes = kernel.write_step(filleted).unwrap();
    let occt = kernel
        .read_step(&step_bytes)
        .expect("the OCCT reader must round-trip its own STEP");
    assert_eq!(
        kernel.backend_of(occt),
        Some(BackendKind::Occt),
        "read_step must report the backend that actually parsed the payload (contract D16 #20)"
    );
    assert_ne!(
        analytic, occt,
        "handles from the two backends must never collide in the AutoKernel namespace (contract D10)"
    );

    let small = kernel.solid_metrics(analytic).unwrap();
    let filleted_metrics = kernel.solid_metrics(occt).unwrap();
    assert_rel(
        small.volume_mm3,
        1000.0,
        1e-12,
        "the analytic handle still answers its own volume",
    );
    assert_rel(
        filleted_metrics.volume_mm3,
        FILLETED_BOX_VOLUME_MM3,
        1e-9,
        "the OCCT handle still answers its own volume",
    );
    assert!(
        small.inertia_world_origin_unit_density.is_none()
            && filleted_metrics.inertia_world_origin_unit_density.is_some(),
        "inertia availability must follow handle ownership (contract D16 #16)"
    );
    println!(
        "T5 handles: analytic={analytic} (vol {:.9}) occt={occt} (vol {:.9})",
        small.volume_mm3, filleted_metrics.volume_mm3
    );
}

#[test]
fn read_step_returns_the_backend_that_actually_parsed_it() {
    // Contract D16 #20: analytic first, but only if it produces a *real* solid (volume > 0 and at
    // least one face, contract D9 decision 3). An OCCT-written STEP lands on the OCCT reader.
    let kernel = AutoKernel::new();
    let box_handle = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let selector = top_edge_along_y([0.0, 40.0, 50.0]);
    let (filleted, _warning) = kernel.apply_fillet(box_handle, &selector, 6.0, "fillet-r6").unwrap();
    let step_bytes = kernel.write_step(filleted).unwrap();
    let step_text = String::from_utf8_lossy(&step_bytes);
    assert!(
        step_text.contains("PCURVE"),
        "the OCCT STEP export must carry PCURVE (the feature the analytic parser cannot use)"
    );

    // Independent proof that the analytic parser really fails on this payload: it is not a routing
    // label we assert from the outside, the analytic backend is asked directly.
    let analytic = HybridGeometryKernel::new();
    let analytic_result = GeometryKernelTrait::read_step(&analytic, &step_bytes);
    match &analytic_result {
        Ok(handle) => {
            let state = analytic.get_solid(*handle).unwrap();
            panic!(
                "the analytic parser must not claim this OCCT STEP as a real solid, got handle {} \
                 (volume {}, faces {})",
                handle,
                state.solid.volume_mm3,
                state.solid.faces.len()
            );
        }
        Err(message) => println!("T5 read_step analytic side = Err: {message}"),
    }

    let handle = kernel
        .read_step(&step_bytes)
        .expect("the OCCT reader must import its own export");
    assert_eq!(
        kernel.backend_of(handle),
        Some(BackendKind::Occt),
        "read_step must return the OCCT-owned handle when the analytic parser failed (contract D16 #20)"
    );
    let volume = kernel.solid_metrics(handle).unwrap().volume_mm3;
    assert_rel(volume, FILLETED_BOX_VOLUME_MM3, 1e-9, "the imported OCCT solid volume");
    // D16 #20: read_step is an entry point, not a degradation, so it records no fallback.
    assert!(
        kernel.fallbacks().is_empty(),
        "read_step must not write a FallbackRecord (contract D16 #20), got {:?}",
        kernel.fallbacks()
    );
    println!("T5 read_step resolved on = Occt, volume={volume:.9}");
}

#[test]
fn draft_extrude_never_silently_loses_draft() {
    // Contract D8 / D16 #3-#4: OCCT has no draft API, so a draft extrusion must stay analytic and
    // must never be silently extruded without draft on OCCT.
    let kernel = AutoKernel::new();
    let profile = [[0.0, 0.0], [100.0, 0.0], [100.0, 80.0], [0.0, 80.0]];

    let straight = kernel
        .extrude_polygon(&profile, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, 0.0, "straight")
        .expect("the analytic backend must extrude a plain profile");
    let drafted = kernel
        .extrude_polygon(&profile, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, 1.5, "drafted")
        .expect("the analytic backend must extrude with a 1.5 deg draft (contract D8)");
    assert_eq!(
        kernel.backend_of(drafted),
        Some(BackendKind::Analytic),
        "draft extrusions are analytic-only in Phase 15A (contract D16 #4)"
    );

    let straight_volume = kernel.solid_metrics(straight).unwrap().volume_mm3;
    let drafted_volume = kernel.solid_metrics(drafted).unwrap().volume_mm3;
    assert_rel(straight_volume, BOX_VOLUME_MM3, 1e-12, "draft = 0 extrusion volume");
    assert!(
        drafted_volume < straight_volume,
        "a positive draft tapers the top inward, so the drafted volume must be smaller: \
         drafted {drafted_volume}, straight {straight_volume}"
    );

    // Closed-form volume of the tapered prism: each *face* moves inward by
    // `inset = distance * tan(draft)` (WP-S5/A01 fix — the previous expectation encoded the
    // bisector-inset defect `inset = distance * tan(draft) / sqrt(2)`, which under-inset every face
    // of a 90 deg corner by sqrt(2) and measured 1.0607 deg for a requested 1.5 deg), so the
    // cross-section at parameter s is (100 - 2*inset*s) x (80 - 2*inset*s) and
    // V = h * (A0 - 180*inset + 4*inset^2/3).
    let inset = 50.0 * 1.5_f64.to_radians().tan();
    let expected = 50.0 * (8000.0 - 180.0 * inset + 4.0 * inset * inset / 3.0);
    assert_rel(drafted_volume, expected, 1e-9, "closed-form draft-extrusion volume");

    assert!(
        !kernel.fallbacks().iter().any(|r| r.feature.contains("extrude")
            || matches!(&r.reason, FallbackReason::BackendError(m) if m.contains("draft"))),
        "no OCCT draft fallback may ever be recorded (contract D8), got {:?}",
        kernel.fallbacks()
    );
    println!(
        "T5 draft: straight_volume={straight_volume:.9} drafted_volume={drafted_volume:.9} \
         closed_form={expected:.9} fallbacks={:?}",
        kernel.fallbacks()
    );
}

#[test]
fn export_snapshot_reports_the_real_volume_before_for_occt_handles() {
    // Contract D16 inference 3 / the T5 lead decision: the OCCT handle table only owns shapes, so
    // `OcctKernel::export_snapshot` writes the fresh-handle placeholder `before = 0, delta = after`.
    // `AutoKernel` owns the per-step record and must overwrite both fields.
    let kernel = AutoKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let base_snapshot = kernel
        .export_snapshot(
            base,
            0,
            "box",
            ConstructiveOpKind::Sketch2D,
            SourceSpanContract {
                start_byte: 0,
                end_byte: 1,
                start_line: 1,
                start_col: 1,
                end_line: 1,
                end_col: 2,
            },
        )
        .unwrap();
    assert_eq!(
        base_snapshot.volume_before_mm3, 0.0,
        "a primitive has no previous volume"
    );
    assert_rel(
        base_snapshot.volume_after_mm3,
        BOX_VOLUME_MM3,
        1e-12,
        "primitive snapshot volume",
    );

    let selector = top_edge_along_y([0.0, 40.0, 50.0]);
    let (filleted, _warning) = kernel.apply_fillet(base, &selector, 6.0, "fillet-r6").unwrap();
    assert_eq!(kernel.backend_of(filleted), Some(BackendKind::Occt));
    let snapshot = kernel
        .export_snapshot(
            filleted,
            1,
            "fillet-r6",
            ConstructiveOpKind::Fillet,
            SourceSpanContract {
                start_byte: 0,
                end_byte: 1,
                start_line: 1,
                start_col: 1,
                end_line: 1,
                end_col: 2,
            },
        )
        .unwrap();

    assert_rel(
        snapshot.volume_before_mm3,
        BOX_VOLUME_MM3,
        1e-12,
        "an OCCT fillet snapshot must report the pre-fillet volume, not the 0.0 placeholder",
    );
    assert_rel(
        snapshot.volume_after_mm3,
        FILLETED_BOX_VOLUME_MM3,
        1e-6,
        "OCCT fillet snapshot volume",
    );
    assert_eq!(
        snapshot.volume_delta_mm3,
        snapshot.volume_after_mm3 - snapshot.volume_before_mm3,
        "volume_delta_mm3 must be recomputed as after - before (contract D16 inference 3)"
    );
    println!(
        "T5 export_snapshot: before={:.9} after={:.9} delta={:.9}",
        snapshot.volume_before_mm3, snapshot.volume_after_mm3, snapshot.volume_delta_mm3
    );
}

#[test]
fn shell_goes_to_occt_first_on_an_analytic_base() {
    // Contract D16 #13: apply_shell is OCCT-first. The analytic base is bridged and OCCT produces
    // the true inward shell (100x80x50 box, open top, t = 2 -> 49792 mm^3, T3 evidence T3.log).
    let kernel = AutoKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let top_face = SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::NormalParallel {
            dir: [0.0, 0.0, 1.0],
            angle_tol_deg: 0.5,
            bidirectional: false,
        },
    };
    let shelled = kernel.apply_shell(base, &top_face, 2.0, "shell-2mm").unwrap();
    assert_eq!(
        kernel.backend_of(shelled),
        Some(BackendKind::Occt),
        "the shell result must be OCCT-owned (contract D16 #13)"
    );
    let volume = kernel.solid_metrics(shelled).unwrap().volume_mm3;
    assert_rel(
        volume,
        49_792.0,
        1e-6,
        "inward open-top shell volume (contract D4/D16 #13)",
    );
    // The base handle stays valid and untouched (features add a version).
    assert_rel(
        kernel.solid_metrics(base).unwrap().volume_mm3,
        BOX_VOLUME_MM3,
        1e-12,
        "base volume after apply_shell",
    );
    assert!(
        kernel.fallbacks().is_empty(),
        "a shell that OCCT performs is the primary route, not a fallback: {:?}",
        kernel.fallbacks()
    );
    println!("T5 shell_goes_to_occt_first: volume={volume:.9}");
}

#[test]
fn transforms_follow_the_occt_handle() {
    // Contract D16 #9/#10 + R1: mirror_solid / translate_solid follow the base handle. On an
    // OCCT-owned base they must stay on OCCT (and never be replayed on the analytic backend).
    let kernel = AutoKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let selector = top_edge_along_y([0.0, 40.0, 50.0]);
    let (filleted, _warning) = kernel.apply_fillet(base, &selector, 6.0, "fillet-r6").unwrap();
    assert_eq!(kernel.backend_of(filleted), Some(BackendKind::Occt));

    let moved = kernel
        .translate_solid(filleted, [1000.0, 0.0, 0.0], "moved")
        .expect("translate_solid on an OCCT handle must succeed (contract D16 #10)");
    assert_eq!(
        kernel.backend_of(moved),
        Some(BackendKind::Occt),
        "translate_solid must follow the OCCT ownership (R1)"
    );
    let moved_metrics = kernel.solid_metrics(moved).unwrap();
    assert_rel(
        moved_metrics.volume_mm3,
        FILLETED_BOX_VOLUME_MM3,
        1e-9,
        "translated volume",
    );
    assert!(
        (moved_metrics.bbox_min_mm[0] - 1000.0).abs() <= 1e-5,
        "translated bbox_min x {} must be 1000 within the loose-box tolerance (contract D12)",
        moved_metrics.bbox_min_mm[0]
    );

    let mirrored = kernel
        .mirror_solid(moved, [1500.0, 0.0, 0.0], [1.0, 0.0, 0.0], false, "mirrored")
        .expect("mirror_solid on an OCCT handle must succeed (contract D16 #9)");
    assert_eq!(
        kernel.backend_of(mirrored),
        Some(BackendKind::Occt),
        "mirror_solid must follow the OCCT ownership (R1)"
    );
    assert_rel(
        kernel.solid_metrics(mirrored).unwrap().volume_mm3,
        FILLETED_BOX_VOLUME_MM3,
        1e-9,
        "mirrored volume",
    );
    assert!(
        kernel.fallbacks().is_empty(),
        "rigid transforms follow the handle; no backend switch happens: {:?}",
        kernel.fallbacks()
    );
    println!(
        "T5 transforms: translated volume={:.9} bbox_min={:?} mirrored volume={:.9}",
        moved_metrics.volume_mm3,
        moved_metrics.bbox_min_mm,
        kernel.solid_metrics(mirrored).unwrap().volume_mm3
    );
}

#[test]
fn analytic_only_methods_fail_honestly_and_never_reach_occt() {
    // Contract D16 #3/#4/#6-#8: extrude/revolve/sweep/loft take no handle operand and are
    // analytic-only. A failure must be an Err plus a record whose two backends are both Analytic
    // (there is no alternate backend to switch to), and OCCT must never be used as a fallback.
    let kernel = AutoKernel::new();

    let extrude_error = kernel
        .extrude_polygon(
            &[[0.0, 0.0], [10.0, 0.0]],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            5.0,
            0.0,
            "two-point",
        )
        .expect_err("a 2-point profile cannot be extruded");
    println!("T5 analytic_only extrude error = {extrude_error}");

    let revolve_error = kernel
        .revolve_profile(&[], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 360.0, "empty-profile")
        .expect_err("an empty revolve profile must fail");
    println!("T5 analytic_only revolve error = {revolve_error}");

    let records = kernel.fallbacks();
    assert_eq!(
        records.len(),
        2,
        "each analytic-only failure records once, got {records:?}"
    );
    for record in &records {
        assert_eq!(record.from_backend, BackendKind::Analytic);
        assert_eq!(
            record.to_backend,
            BackendKind::Analytic,
            "an analytic-only method has no alternate backend to fall back to: {record:?}"
        );
        assert!(
            matches!(record.reason, FallbackReason::BackendError(_)),
            "the failure reason must be BackendError, got {record:?}"
        );
    }
    assert_eq!(records[0].feature, "extrude_polygon");
    assert_eq!(records[1].feature, "revolve_profile");
    // A draft extrusion failure uses the D8 feature label, and it must not be routed to OCCT.
    let draft_error = kernel
        .extrude_polygon(
            &[[0.0, 0.0], [10.0, 0.0]],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            5.0,
            1.5,
            "draft-two-point",
        )
        .expect_err("a 2-point draft profile cannot be extruded");
    println!("T5 analytic_only draft error = {draft_error}");
    let records = kernel.fallbacks();
    assert_eq!(records.last().unwrap().feature, "extrude_polygon(draft)");
}
