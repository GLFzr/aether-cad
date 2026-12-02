//! TENTH AUDIT PROBE — the shell export bug through the *documented user surface*:
//! DSL `|> shell(...)` -> evaluator -> MCP/HTTP export path -> STEP re-import.
//!
//! cargo test -p aether-app --test audit_probe10 -- --nocapture --test-threads=1

use aether_contracts::GeometryKernelTrait;
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use serde_json::json;

#[test]
fn audit_probe_matrix_10() {
    println!("\n=========== PROBE 10: DSL shell -> export ===========\n");

    let src = r#"
param wall = 2.0mm;
let part = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm) |> shell(open_faces = faces(normal ~ +Z), thickness = wall);
"#;
    let module = match parse_aether_module(src) {
        Ok(m) => m,
        Err(d) => {
            println!(
                "AUDIT_PROBE {}",
                json!({"id":"J1_dsl_shell_export","verdict":"PANIC","metric":{"parse_error":d.message},"note":"DSL shell parse"})
            );
            return;
        }
    };
    let mut ev = IncrementalDagEvaluator::new();
    let kernel = HybridGeometryKernel::new();
    let rep = match ev.evaluate(&module, &kernel) {
        Ok(r) => r,
        Err(e) => {
            println!(
                "AUDIT_PROBE {}",
                json!({"id":"J1_dsl_shell_export","verdict":"PANIC","metric":{"eval_error":e},"note":"DSL shell eval"})
            );
            return;
        }
    };
    let solid = rep.final_handle.and_then(|h| kernel.get_solid(h).ok()).unwrap();
    let in_process = solid.solid.volume_mm3;

    let mut w = StepPart21Writer::new(false);
    let stp = w.compile_brep_solid_to_stp_string(&solid.solid);
    let reparsed = StepPart21Parser::parse_stp_to_solid(&stp).ok();
    let rt = reparsed.as_ref().map(|e| tessellate_exact_brep_to_solid(e).volume_mm3);
    // analytic shell: floor 100*80*2 + 2*(100*2*48) + 2*(76*2*48)
    let analytic = 100.0 * 80.0 * 2.0 + 2.0 * (100.0 * 2.0 * 48.0) + 2.0 * (76.0 * 2.0 * 48.0);
    println!(
        "AUDIT_PROBE {}",
        json!({
            "id": "J1_dsl_shell_export",
            "verdict": if rt.map(|r| (r - analytic).abs() / analytic < 0.01).unwrap_or(false) { "works" } else { "BROKEN" },
            "metric": {
                "dsl_steps": rep.snapshots.len(),
                "in_process_volume_mm3": in_process,
                "analytic_shell_volume_mm3": analytic,
                "step_bytes": stp.len(),
                "step_manifold": stp.matches("MANIFOLD_SOLID_BREP").count(),
                "step_faceted": stp.matches("FACETED_BREP").count(),
                "reimported_volume_mm3": rt,
                "ratio": rt.map(|r| r / analytic.max(1.0)),
                "note": "a user who writes `|> shell(...)` in the DSL and exports via the MCP/HTTP \
                         bundle gets a STEP file describing the un-shelled solid"
            },
            "note": "DSL shell op -> evaluator -> STEP export -> re-import"
        })
    );
}
