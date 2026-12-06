use aether_contracts::ConstructiveStepSnapshot;
use aether_lang::parser::parse_aether_module;
use aether_lang::rewriter::BidirectionalAstRewriter;

/// Absolute tolerance (mm) below which two fillet radii are the same radius.
///
/// A self-healing patch rewrites the requested radius to the warning's `fallback_value_mm`. When the
/// two numbers are equal (within this tolerance) the patch cannot change the model: the degradation
/// is not a reduced radius at all. WP-K4's partially feasible fillet is exactly that shape (the
/// selection is reduced, every applied edge keeps the requested radius).
const RADIUS_NOOP_ABS_TOL_MM: f64 = 1e-9;
/// Relative companion of [`RADIUS_NOOP_ABS_TOL_MM`] (large radii keep float round-off slack).
const RADIUS_NOOP_REL_TOL: f64 = 1e-9;

/// One healing patch that was **not** applied because it would not change the model.
#[derive(Debug, Clone, PartialEq)]
pub struct HealingNoOp {
    /// Snapshot step index that carried the warning (contract D16 #15: snapshot order = step order).
    pub step_index: usize,
    /// Radius the caller asked for, in mm.
    pub requested_value_mm: f64,
    /// Radius the warning proposed as the patch, in mm.
    pub fallback_value_mm: f64,
    /// Why applying it cannot change the source.
    pub reason: String,
}

/// Result of one healing pass: the rewritten source, how many patches really changed it, and the
/// patches that were skipped because they are no-ops.
#[derive(Debug, Clone)]
pub struct HealingOutcome {
    pub source: String,
    /// Number of snapshots whose source really changed. Reported as `patches_applied`.
    pub applied: usize,
    /// Warnings whose proposed patch would be a no-op (review H1). Never counted in `applied`.
    pub noop_patches: Vec<HealingNoOp>,
}

pub struct SelfHealingOrchestrator;

impl SelfHealingOrchestrator {
    /// Automatically patch `.aether` source code for all `healing_warning` steps (fillet radius
    /// degradation) and DFM-CNC-001 sharp concave corner suggestions.
    ///
    /// Review H1: a warning is only "healed" when the rewrite really changes the source. A
    /// partially feasible fillet (WP-K4) reports `fallback_value_mm == requested_value_mm`: nothing
    /// was shrunk, the *selection* was reduced, so rewriting the radius to the same number changes
    /// nothing. Such patches are collected in [`HealingOutcome::noop_patches`] and the caller must
    /// report the whole run as an explicit no-op instead of "Applied N patch(es)".
    pub fn apply_healing_patches_report(
        source: &str,
        snapshots: &[ConstructiveStepSnapshot],
    ) -> Result<HealingOutcome, String> {
        let mut cur_src = source.to_string();
        let mut applied = 0usize;
        let mut noop_patches: Vec<HealingNoOp> = Vec::new();

        for snap in snapshots {
            let Some(ref warn) = snap.healing_warning else {
                continue;
            };
            let requested = warn.requested_value_mm;
            let fallback = warn.fallback_value_mm;
            let tolerance = RADIUS_NOOP_ABS_TOL_MM.max(requested.abs() * RADIUS_NOOP_REL_TOL);
            let shrunk = (fallback - requested).abs() > tolerance && fallback.is_finite() && requested.is_finite();
            if !shrunk {
                noop_patches.push(HealingNoOp {
                    step_index: snap.step_index,
                    requested_value_mm: requested,
                    fallback_value_mm: fallback,
                    reason: format!(
                        "the degradation warning requests {requested:.6} mm but the warning's fallback is \
                         {fallback:.6} mm (delta <= {tolerance:.1e} mm): nothing was shrunk, so rewriting \
                         `radius` cannot change the source. The degradation is a reduced selection \
                         (skipped edge ids: {:?}), not a reduced radius",
                        warn.offending_edge_ids
                    ),
                });
                continue;
            }
            let ast = parse_aether_module(&cur_src).map_err(|e| e.to_string())?;
            let Ok(updated) = BidirectionalAstRewriter::rewrite_step_argument(
                &cur_src,
                &ast,
                snap.step_index,
                "radius",
                fallback,
            ) else {
                noop_patches.push(HealingNoOp {
                    step_index: snap.step_index,
                    requested_value_mm: requested,
                    fallback_value_mm: fallback,
                    reason: "the AST rewriter could not rewrite this step's radius argument".to_string(),
                });
                continue;
            };
            // Text robustness: a rewriter may reformat the literal (`20.0mm` -> `20.000mm`) without
            // changing the value. The numeric delta above is the authority; this check only catches
            // a rewrite that produces byte-identical output for another reason.
            if updated == cur_src {
                noop_patches.push(HealingNoOp {
                    step_index: snap.step_index,
                    requested_value_mm: requested,
                    fallback_value_mm: fallback,
                    reason: "the rewritten source is byte-identical to the current source".to_string(),
                });
                continue;
            }
            cur_src = updated;
            applied += 1;
        }
        Ok(HealingOutcome {
            source: cur_src,
            applied,
            noop_patches,
        })
    }

    /// Backwards-compatible wrapper: `(patched_source, applied)`.
    ///
    /// Callers that need to distinguish "applied" from "no-op" must use
    /// [`Self::apply_healing_patches_report`]; this wrapper is kept for the historical call shape.
    pub fn apply_healing_patches(
        source: &str,
        snapshots: &[ConstructiveStepSnapshot],
    ) -> Result<(String, usize), String> {
        let outcome = Self::apply_healing_patches_report(source, snapshots)?;
        Ok((outcome.source, outcome.applied))
    }
}
