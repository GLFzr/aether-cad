//! `OPEN-BEVEL-01` — the tripwire for a defect that is **open**, not fixed.
//!
//! `edges(convex)` on the triangular prism selects 9 convex edges and the fillet asks for R2 on all
//! of them. The body that comes out has **8** R2 blends on **13** faces; one selected edge never gets
//! its blend, because the boolean result for it is rejected by the watertight gate
//! (`crates/aether-kernel/src/healing.rs`, the `next_solid.is_watertight` test on the subtraction
//! result). `raw/fp/run1.log` in this wave's evidence shows the sequence: nine cuts issued, one
//! result reported `tri_boundary=3 ... 13 faces, 223 verts wt=false`, and its **mirror twin** — same
//! nominal cutter, differing only in the 13th significant digit of its volume — accepted on the very
//! same base. So the defect is a triangulation asymmetry, not an impossible fillet.
//!
//! This test therefore asserts the *defective* state on purpose:
//!
//! * it is a **tripwire**, not an endorsement. On the day the ninth blend is applied, this test
//!   **must fail** — 14 faces / 9 R2 blends / ~802.93 mm² of blend area / `removed_fraction` ≈ 0.03624
//!   instead of 0.03046;
//! * when that day comes, do **not** loosen the bands here. Re-pin them to the complete body, and
//!   change the expectation in `crates/aether-mcp/tests/wp_s9_honesty.rs:242` from `0.03046` to the
//!   complete value (`~0.03624`, a constant change, not a wider interval). That expectation currently
//!   pins the **incomplete** solid, which is exactly why DEBUG-S9's determinism fix could not also be
//!   a correctness fix.
//!
//! Determinism and correctness are separate claims. DEBUG-S9 proved the former: this same source now
//! gives this same (incomplete) body in the same process and across processes. It did not, and could
//! not, make the ninth bevel succeed.

use aether_contracts::ConstructiveOpKind;
use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::json;

const SOURCE: &str = r#"
sketch tri {
    point p0 = [0.0, 0.0];
    point p1 = [40.0, 0.0];
    point p2 = [20.0, 30.0];
    line e0(p0, p1);
    line e1(p1, p2);
    line e2(p2, p0);
}
let f = extrude(sketch = tri, distance = 20.0mm)
    |> fillet(target = edges(convex), radius = 2.0mm);
"#;

/// Selected convex edges of the extruded triangular prism: 3 on the bottom, 3 on the top, 3 vertical.
const SELECTED_EDGES: usize = 9;

#[test]
fn ninth_bevel_is_still_dropped_and_that_is_tracked() {
    let mut state = McpWorkspaceState::default();
    let applied = dispatch_mcp_tool(&mut state, "aether_apply_code_patch", &json!({ "source_code": SOURCE }))
        .expect("MCP tool must dispatch");
    assert_eq!(applied["supported"], true, "the fixture must evaluate: {applied}");

    let fillet = state
        .snapshots
        .iter()
        .find(|snapshot| snapshot.op_kind == ConstructiveOpKind::Fillet)
        .expect("the fixture must produce a Fillet snapshot");

    // ---- the defect: 8 blends where 9 edges were selected --------------------------------------
    let blends: Vec<_> = fillet
        .faces
        .iter()
        .filter(|face| face.cylinder_radius_mm.is_some_and(|r| (r - 2.0).abs() < 1e-6))
        .collect();
    let blend_area: f64 = blends.iter().map(|face| face.area_mm2).sum();
    println!(
        "OPEN-BEVEL-01: faces={} r2_blends={} of {} selected, blend_area={:.3} mm^2, mesh_verts={}",
        fillet.faces.len(),
        blends.len(),
        SELECTED_EDGES,
        blend_area,
        fillet.main_solid_mesh.positions.len() / 3,
    );

    assert_eq!(
        blends.len(),
        SELECTED_EDGES - 1,
        "OPEN-BEVEL-01 is expected to be OPEN: 8 of the 9 selected convex edges carry an R2 blend, so \
         this tripwire must only go red on the day the ninth one is applied — the complete body has 9 \
         blends on 14 faces. If you are reading this because the count moved, read the module docs \
         before touching the numbers: re-pin them to the complete body and change the `0.03046` \
         expectation in wp_s9_honesty.rs instead of widening any band."
    );
    assert_eq!(
        fillet.faces.len(),
        13,
        "the incomplete body is 5 planar faces + 8 blends; the complete one is 14"
    );
    assert!(
        (blend_area - 746.626).abs() < 0.05,
        "the 8 blends cover 746.626 mm^2; 9 blends cover ~802.93 mm^2 (got {blend_area:.3})"
    );

    // ---- and the volume that wp_s9_honesty pins is this incomplete solid -------------------------
    let removed_fraction = (fillet.volume_before_mm3 - fillet.volume_after_mm3) / fillet.volume_before_mm3;
    assert!(
        removed_fraction < 0.033,
        "the incomplete body removes 0.03046 of the volume; the complete one removes 0.03624. \
         Got {removed_fraction:.8}, which is not the 8-blend branch"
    );
    assert!(
        (removed_fraction - 0.03046236).abs() < 5e-4,
        "expected the tracked incomplete value 0.03046236 (got {removed_fraction:.8})"
    );

    // ---- the honesty gap that makes this worth tracking ----------------------------------------
    // The audit calls the step `verified` even though one requested blend is missing: it verifies the
    // radius identity of the blends that *were* produced, and nothing compares the produced count
    // against the selection. That comparison is part of OPEN-BEVEL-01.
    let audit =
        dispatch_mcp_tool(&mut state, "aether_audit_geometry_health", &json!({})).expect("MCP tool must dispatch");
    let check = audit["fillet_checks"]
        .as_array()
        .and_then(|checks| checks.first())
        .expect("the fillet step must carry a fillet_check record");
    assert_eq!(
        check["status"], "verified",
        "the audit still judges the step verified: {check}"
    );
    assert_eq!(
        check["radius_identity"], "pass",
        "the produced blends really are R2: {check}"
    );
    assert_eq!(check["measured_radius_mm"], 2.0, "measured radius: {check}");

    let produced = dispatch_mcp_tool(
        &mut state,
        "aether_query_topology_selector",
        &json!({ "feature_name": "fillet" }),
    )
    .expect("MCP tool must dispatch");
    assert_eq!(
        produced["matched_count"], 8,
        "the fillet feature owns 8 faces, not 9 — the public selector agrees with the snapshot"
    );
}
