//! WP-S2 — 表示诚实, part 2: the D17 five-field record that a degraded result must carry
//! (contract `T15.0b_contract.md` D17).
//!
//! This file is the one that cannot even compile against the unfixed kernel — which is exactly D17's
//! diagnosis: the result object had **no place** to write "what representation this is, whether it was
//! degraded, why, how accurate, and which schema". Register S05 (silent OCCT → faceted fallback) and
//! S06/A07 (faceted STEP pretending to be a normal export) are both consequences.
//!
//! | test | register | pinned fields |
//! |---|---|---|
//! | `fillet_fallback_reports_actual_radius` | S05/S09 | `representation = FACETED_BREP`, `degraded = true`, reason states the **measured** radius (not the requested one) and the chord bound, `accuracy = APPROXIMATE(mm)` |
//! | `faceted_step_marks_degraded` | S06/A07 | faceted export → `degraded = true` + reason + `schema` equal to the `FILE_SCHEMA` really written; the exact export stays `degraded = false` / `EXACT` |

use aether_contracts::{
    AccuracyKind, AccuracyUnit, GeometryKernelTrait, RepresentationKind, SemanticPredicateContract,
    SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::healing::apply_fillet_with_self_healing_report;
use aether_kernel::tessellator::HybridGeometryKernel;

/// `L` mm top edge of a plate that runs along +Y at `x = 0, z = top`.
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

/// Measured radii of the cylindrical blend faces this feature really produced.
fn measured_blend_radii(solid: &aether_kernel::brep::BRepSolid, feature_tag: &str) -> Vec<f64> {
    let mut radii: Vec<f64> = solid
        .faces
        .iter()
        .filter(|f| f.provenance_feature == feature_tag)
        .filter_map(|f| f.cylinder_radius_mm)
        .filter(|r| r.is_finite() && *r > 0.0)
        .collect();
    radii.sort_by(|a, b| a.partial_cmp(b).unwrap());
    radii.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    radii
}

/// S05 / S09: a degraded fillet must report the radius the geometry **really has**, through D17.
///
/// A `100 x 100 x 50` plate asked for radius 60 mm: the analytic kernel's 12-step binary search caps the
/// radius below the 50 mm plate thickness (`max_safe = 49`), so the produced blend is ~48 mm. The old
/// code returned `Ok` plus a warning whose number was the planner's target, and nothing said that the
/// blend surface is a faceted approximation of the rolling-ball arc.
#[test]
fn fillet_fallback_reports_actual_radius() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 100.0, 50.0, "plate").expect("plate");
    let base_st = kernel.get_solid(base).expect("base state");
    let selector = top_edge_along_y([0.0, 50.0, 50.0]);
    let selected = kernel.query_selector(base, &selector).expect("selector");
    assert_eq!(
        selected.len(),
        1,
        "fixture must select exactly one edge, got {selected:?}"
    );

    let (filleted, report) = apply_fillet_with_self_healing_report(&base_st.solid, &selector, 60.0, "fillet-r60")
        .expect("a radius-degraded fillet is a degraded result, not an error");

    // --- the number that is reported is the number the geometry has -------------------------------
    let measured = measured_blend_radii(&filleted, "fillet-r60");
    assert!(
        !measured.is_empty(),
        "the filleted solid must contain the blend face of feature 'fillet-r60'"
    );
    let measured_radius = *measured.last().expect("non-empty");
    assert!(
        (report.actual_radius_mm - measured_radius).abs() < 1e-9,
        "reported radius {:.9} mm must be the MEASURED blend radius {:.9} mm, not the planned one",
        report.actual_radius_mm,
        measured_radius
    );
    assert!(
        (report.actual_radius_mm - 60.0).abs() > 1.0,
        "the reported radius {:.6} mm must not echo the requested 60 mm (register S05/S09)",
        report.actual_radius_mm
    );
    assert!(report.actual_radius_mm < report.requested_radius_mm);
    assert!(
        report.actual_radius_mm <= report.max_safe_radius_mm + 1e-9,
        "the applied radius {:.6} mm cannot exceed the max safe span {:.6} mm",
        report.actual_radius_mm,
        report.max_safe_radius_mm
    );

    // --- D17 five fields --------------------------------------------------------------------------
    let honesty = &report.honesty;
    assert_eq!(
        honesty.representation,
        RepresentationKind::FacetedBrep,
        "the analytic fillet approximates the rolling-ball arc with planar chord facets"
    );
    assert!(
        honesty.degraded,
        "a deferred/faceted fillet is knowingly worse than the request"
    );
    honesty
        .validate_in_memory()
        .expect("D17 rules 1-4 + the in-memory schema rule must hold for an in-memory result");
    let reason = honesty
        .degraded_reason
        .as_deref()
        .expect("D17 rule 1: degraded requires a reason");
    assert!(
        reason.contains(&format!("{:.3}", measured_radius)),
        "the D17 reason must state the measured radius {measured_radius:.3} mm, got: {reason}"
    );
    assert!(
        reason.contains(&format!("{:.3}", 60.0)),
        "the D17 reason must state the requested radius 60.000 mm, got: {reason}"
    );
    assert_eq!(
        honesty.accuracy.kind,
        AccuracyKind::Approximate,
        "a 2-facet arc has a known positive chord bound, so it is not `Exact` and not `Unknown`"
    );
    assert_eq!(
        honesty.accuracy.unit,
        AccuracyUnit::Millimeter,
        "the chord bound is a length in millimetres"
    );
    let chord_bound = honesty.accuracy.value.expect("an Approximate bound carries a value");
    assert!(
        chord_bound > 0.0 && chord_bound < measured_radius,
        "chord bound {chord_bound:.6} mm must be positive and smaller than the radius {measured_radius:.6} mm"
    );

    // --- the legacy warning channel now agrees with the measurement ------------------------------
    let warning = report
        .warning
        .as_ref()
        .expect("a radius-degraded fillet still emits the D15.2 self-healing warning");
    assert!(
        (warning.fallback_value_mm - measured_radius).abs() < 1e-9,
        "SelfHealingWarningContract.fallback_value_mm {:.9} must equal the measured radius {:.9}",
        warning.fallback_value_mm,
        measured_radius
    );
    assert!((warning.requested_value_mm - 60.0).abs() < 1e-12);
    assert_eq!(warning.offending_edge_ids, vec![selected[0]]);

    println!(
        "S05 requested=60.000 measured={:.6} max_safe={:.6} chord_bound={:.6} reason={}",
        report.actual_radius_mm, report.max_safe_radius_mm, chord_bound, reason
    );
}

/// S06/A07: a solid with no exact analytic B-Rep can only be written as `FACETED_BREP`; that export is
/// a degradation and must carry the D17 record, with the schema it really declares.
#[test]
fn faceted_step_marks_degraded() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");
    let (filleted, _warning) = kernel
        .apply_fillet(base, &top_edge_along_y([0.0, 40.0, 50.0]), 6.0, "fillet-r6")
        .expect("a legal radius fillet must succeed");
    let state = kernel.get_solid(filleted).expect("filleted state");
    let box_volume = kernel.solid_metrics(base).expect("box metrics").volume_mm3;
    assert!(
        state.solid.volume_mm3 < box_volume,
        "sanity: the fillet must have removed material ({box_volume} -> {})",
        state.solid.volume_mm3
    );

    let (bytes, honesty) = kernel
        .write_step_with_honesty(filleted)
        .expect("the fillet result must export");
    let text = String::from_utf8_lossy(&bytes);

    // --- the file itself is honest (register S06/A07) ----------------------------------------------
    assert!(
        text.contains("FACETED_BREP"),
        "fixture precondition: a faceted-arc fillet has no exact B-Rep, so the export is FACETED_BREP"
    );
    assert!(
        !text.contains("MANIFOLD_SOLID_BREP"),
        "the file must not claim an exact MANIFOLD_SOLID_BREP representation it cannot deliver"
    );
    let description = text
        .lines()
        .find(|line| line.contains("FILE_DESCRIPTION"))
        .expect("a STEP file has a FILE_DESCRIPTION header");
    assert!(
        description.contains("DEGRADED"),
        "a FACETED_BREP export must say DEGRADED in the file header, got: {description}"
    );

    // --- D17 five fields --------------------------------------------------------------------------
    assert_eq!(honesty.representation, RepresentationKind::FacetedBrep);
    assert!(honesty.degraded, "a faceted export is a degradation (D17 rule 2)");
    honesty
        .validate()
        .expect("D17 rules 1-4 must hold for the file-backed export record");
    honesty
        .validate_schema_against_step(&bytes)
        .expect("D17 rule 4: the claimed schema must equal the FILE_SCHEMA the bytes declare");
    let reason = honesty
        .degraded_reason
        .as_deref()
        .expect("D17 rule 1: degraded requires a reason");
    assert!(
        reason.contains("FACETED_BREP"),
        "the reason must name the representation that was written, got: {reason}"
    );
    assert!(
        reason.contains("exact_brep is None") || reason.contains("no analytic B-Rep"),
        "the reason must state the threshold that was not met, got: {reason}"
    );
    assert!(
        reason.contains("curved"),
        "the reason must state how many faces are curved/non-coalescable, got: {reason}"
    );

    // --- non-regression: the genuinely exact path stays exact -------------------------------------
    let plain_box = kernel.create_box(100.0, 80.0, 50.0, "exact-box").expect("box");
    let (exact_bytes, exact_honesty) = kernel
        .write_step_with_honesty(plain_box)
        .expect("a plain analytic box must export");
    let exact_text = String::from_utf8_lossy(&exact_bytes);
    assert!(
        exact_text.contains("MANIFOLD_SOLID_BREP"),
        "the exact path must still write MANIFOLD_SOLID_BREP"
    );
    assert!(
        !exact_honesty.degraded,
        "a genuinely exact export must NOT be marked degraded: {exact_honesty:?}"
    );
    assert_eq!(exact_honesty.representation, RepresentationKind::ManifoldSolidBrep);
    assert_eq!(exact_honesty.accuracy.kind, AccuracyKind::Exact);
    assert!(
        exact_honesty.degraded_reason.is_none(),
        "D17 rule 1 converse: no reason without a degradation"
    );
    exact_honesty
        .validate_schema_against_step(&exact_bytes)
        .expect("D17 rule 4 must hold for the exact export too");

    println!(
        "S06 faceted export degraded: representation={:?} schema={:?} reason={}",
        honesty.representation, honesty.schema, reason
    );
    println!(
        "S06 exact control: representation={:?} degraded={} schema={:?}",
        exact_honesty.representation, exact_honesty.degraded, exact_honesty.schema
    );
}
