//! `OPEN-BEVEL-01` — a **backend-scoped** defect, tracked per build.
//!
//! `edges(convex)` on the triangular prism selects 9 convex edges and the fillet asks for R2 on all
//! of them. What the body actually gets depends on which kernel built it:
//!
//! | build | R2 blends | faces | blend area | mesh verts |
//! | --- | --- | --- | --- | --- |
//! | **analytic** (`--no-default-features`) | **8 of 9** | 13 | 746.624 mm² | 1302 |
//! | **OCCT** (`--features occt`, the product default) | **9 of 9** | 20 | 773.855 mm² | 1686 |
//!
//! So `OPEN-BEVEL-01` is an **analytic-backend** defect. The OCCT path that the product actually
//! ships applies all nine; the analytic path — the library-level fallback — drops one, because the
//! boolean result for it is rejected by the watertight gate (`crates/aether-kernel/src/healing.rs`,
//! the `next_solid.is_watertight` test on the subtraction result). `raw/fp/run1.log` shows that
//! sequence: nine cuts issued, one result reported `tri_boundary=3 ... 13 faces, 223 verts wt=false`,
//! and its **mirror twin** — same nominal cutter, differing only in the 13th significant digit of its
//! volume — accepted on the very same base. A triangulation asymmetry, not an impossible fillet.
//!
//! This test is a **tripwire, not an endorsement**. Both branches assert the measured state of their
//! own backend, so neither silently passes by being lenient:
//!
//! * on the **analytic** build it asserts the defective 8-of-9 body. On the day the ninth blend is
//!   applied there, this branch **must go red**. Re-pin it to the complete body, and change the
//!   expectation in `crates/aether-mcp/tests/wp_s9_honesty.rs:242` from `0.03046` to the complete
//!   value — a constant change, never a wider interval.
//! * on the **OCCT** build it asserts that all nine blends are present, i.e. it asserts the defect is
//!   *absent* from the shipped product path.
//!
//! Determinism and correctness are separate claims, and so are the two backends. DEBUG-S9 proved
//! determinism on the analytic path: the same source now gives the same (incomplete) body in the same
//! process and across processes. It did not make the analytic ninth bevel succeed, and it never had
//! to — OCCT already applies it.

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

    // Every solid-derived number is captured before the first `&mut state` call: the snapshot borrows
    // the workspace, and the audit/selector calls below need it mutably.
    let (faces, blend_count, blend_area, mesh_verts, removed_fraction) = {
        let fillet = state
            .snapshots
            .iter()
            .find(|snapshot| snapshot.op_kind == ConstructiveOpKind::Fillet)
            .expect("the fixture must produce a Fillet snapshot");
        let blends: Vec<_> = fillet
            .faces
            .iter()
            .filter(|face| face.cylinder_radius_mm.is_some_and(|r| (r - 2.0).abs() < 1e-6))
            .collect();
        (
            fillet.faces.len(),
            blends.len(),
            blends.iter().map(|face| face.area_mm2).sum::<f64>(),
            fillet.main_solid_mesh.positions.len() / 3,
            (fillet.volume_before_mm3 - fillet.volume_after_mm3) / fillet.volume_before_mm3,
        )
    };
    let build = if cfg!(feature = "occt") { "occt" } else { "analytic" };
    println!(
        "OPEN-BEVEL-01: build={build} faces={faces} r2_blends={blend_count} of {SELECTED_EDGES} \
         selected, blend_area={blend_area:.3} mm^2, mesh_verts={mesh_verts}, frac={removed_fraction:.8}"
    );

    // ---- the honesty gap that makes this worth tracking, true on both backends ----------------
    // The audit calls the step `verified` and verifies the radius of the blends that *were* produced;
    // nothing compares the produced blend count against the selection.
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

    // ---- per-backend state ----------------------------------------------------------------
    #[cfg(feature = "occt")]
    {
        // The shipped product path: all nine requested blends are present. This is an assertion that
        // the defect is ABSENT here — if it ever regresses, this branch fails.
        assert_eq!(
            blend_count,
            SELECTED_EDGES,
            "the OCCT build applies all {SELECTED_EDGES} requested R2 blends; if this dropped to {} \
             then OPEN-BEVEL-01 stopped being analytic-only",
            SELECTED_EDGES - 1
        );
        assert_eq!(faces, 20, "the OCCT body is 20 faces (got {faces})");
        assert!(
            (blend_area - 773.855).abs() < 0.05,
            "the 9 OCCT blends cover 773.855 mm^2 (got {blend_area:.3})"
        );
        assert_eq!(
            mesh_verts, 1686,
            "the OCCT tessellation is 1686 vertices (got {mesh_verts})"
        );
        // cadrum publishes no feature provenance (contract D7.1), so the feature-scoped selector must
        // *refuse* here rather than invent a face set. A silent wrong answer would be the defect.
        let refusal = dispatch_mcp_tool(
            &mut state,
            "aether_query_topology_selector",
            &json!({ "feature_name": "fillet" }),
        )
        .expect_err("the OCCT backend publishes no feature provenance: the selector must refuse");
        assert!(
            refusal.contains("not supported by the OCCT backend"),
            "the refusal must name the limitation, got: {refusal}"
        );
        // Not the analytic value: the two backends remove different amounts and only look alike
        // through the width of wp_s9_honesty's +-5e-3 band (see REPORT §5.2).
        assert!(
            (removed_fraction - 0.02840836).abs() < 5e-4,
            "the complete OCCT body removes 0.02840836 of the volume; the incomplete analytic body \
             removes 0.03046236 — they are different geometry, not one number (got \
             {removed_fraction:.8})"
        );
    }

    #[cfg(not(feature = "occt"))]
    {
        // The library-level analytic path: OPEN-BEVEL-01 is OPEN here. This branch is expected to go
        // red the day the analytic boolean stops losing the ninth bevel.
        assert_eq!(
            blend_count,
            SELECTED_EDGES - 1,
            "OPEN-BEVEL-01 is expected to be OPEN on the analytic backend: 8 of the 9 selected convex \
             edges carry an R2 blend, so this tripwire must only go red on the day the ninth one is \
             applied — the complete body has 9 blends on 14 faces. Read the module docs before \
             touching the numbers: re-pin them to the complete body and change the `0.03046` \
             expectation in wp_s9_honesty.rs instead of widening any band."
        );
        assert_eq!(
            faces, 13,
            "the incomplete analytic body is 5 planar faces + 8 blends (got {faces})"
        );
        assert!(
            (blend_area - 746.626).abs() < 0.05,
            "the 8 blends cover 746.626 mm^2; 9 blends cover ~802.93 mm^2 (got {blend_area:.3})"
        );
        assert_eq!(
            mesh_verts, 1302,
            "the analytic tessellation is 1302 vertices (got {mesh_verts})"
        );
        let produced = dispatch_mcp_tool(
            &mut state,
            "aether_query_topology_selector",
            &json!({ "feature_name": "fillet" }),
        )
        .expect("MCP tool must dispatch");
        assert_eq!(
            produced["matched_count"],
            (SELECTED_EDGES - 1) as u64,
            "the fillet feature owns 8 faces on analytic — the public selector agrees with the \
             snapshot"
        );
        assert!(
            (removed_fraction - 0.03046236).abs() < 5e-4,
            "the incomplete body removes 0.03046236 of the volume; the complete one removes \
             0.03624380 (got {removed_fraction:.8})"
        );
    }
}
