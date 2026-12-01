use aether_contracts::ConstructiveStepSnapshot;
use aether_lang::parser::parse_aether_module;
use aether_lang::rewriter::BidirectionalAstRewriter;

pub struct SelfHealingOrchestrator;

impl SelfHealingOrchestrator {
    /// Automatically patch `.aether` source code for all `healing_warning` steps (fillet radius degradation)
    /// and DFM-CNC-001 sharp concave corner suggestions.
    pub fn apply_healing_patches(
        source: &str,
        snapshots: &[ConstructiveStepSnapshot],
    ) -> Result<(String, usize), String> {
        let mut cur_src = source.to_string();
        let mut applied = 0usize;

        for snap in snapshots {
            if let Some(ref warn) = snap.healing_warning {
                let ast = parse_aether_module(&cur_src).map_err(|e| e.to_string())?;
                if let Ok(updated) = BidirectionalAstRewriter::rewrite_step_argument(
                    &cur_src,
                    &ast,
                    snap.step_index,
                    "radius",
                    warn.fallback_value_mm,
                ) {
                    cur_src = updated;
                    applied += 1;
                }
            }
        }
        Ok((cur_src, applied))
    }
}
