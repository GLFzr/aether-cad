//! DEBUG-S9 regression: the same sketch source must produce the same solid, twice, in one process.
//!
//! The contour walk in `aether-lang`'s `extract_profile` used to take its seed segment from
//! `EntityNames.lines`, a `HashMap`. `RandomState` reseeds each map instance, so the emitted polygon
//! started at a different corner of the very same triangle on almost every evaluation. That rotation
//! is geometrically invisible but renumbers every downstream vertex, which changes the BSP cut order
//! and the ear-clip anchors in the kernel — enough to flip the last bevel of an `edges(convex)` fillet
//! between "rejected" (3.046 %) and "accepted" (3.624 %) volume removal.
//!
//! This test pins the observable that used to flip: the fillet snapshot volumes. Two fresh
//! `McpWorkspaceState`s in the same process are two fresh `HashMap` instances, so before the fix this
//! assertion failed on ~6 of every 8 runs.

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

/// Evaluate the fixture on a **fresh** workspace and return `(before, after)` fillet volumes.
fn fillet_volumes() -> (f64, f64) {
    let mut state = McpWorkspaceState::default();
    let applied = dispatch_mcp_tool(
        &mut state,
        "aether_apply_code_patch",
        &json!({ "source_code": SOURCE }),
    )
    .expect("MCP tool must dispatch");
    assert_eq!(applied["supported"], true, "the fixture must evaluate: {applied}");
    let snapshot = state
        .snapshots
        .iter()
        .find(|snapshot| snapshot.op_kind == ConstructiveOpKind::Fillet)
        .expect("the fixture must produce a Fillet snapshot");
    (snapshot.volume_before_mm3, snapshot.volume_after_mm3)
}

#[test]
fn the_same_sketch_source_yields_the_same_fillet_solid_every_time() {
    let (before, after) = fillet_volumes();
    assert_eq!(before, 12_000.0, "the extruded triangle section is 600 mm^2 x 20 mm");

    // Sixteen fresh workspaces: sixteen fresh `RandomState` seeds. The pre-fix code spread these
    // over exactly two values (11_634.451736 / 11_565.074348); the fixed code must not move at all.
    for iteration in 0..16 {
        let (b, a) = fillet_volumes();
        assert_eq!(
            (b, a),
            (before, after),
            "iteration {iteration} produced a different fillet solid: \
             before {b} after {a}, but the first evaluation gave before {before} after {after}. \
             A difference here means some geometry-affecting order still comes from a hash table"
        );
    }

    let removed_fraction = (before - after) / before;
    // Printed so two independent processes can be diffed by eye (`-- --nocapture`): the numbers
    // below are the ones that used to alternate between runs.
    println!(
        "determinism probe: before={before:.6} after={after:.6} frac={removed_fraction:.8}"
    );
    assert!(
        (removed_fraction - 0.03046).abs() < 5e-3,
        "the legal triangle fillet removes ~3.04% (got {:.5})",
        removed_fraction
    );
}
