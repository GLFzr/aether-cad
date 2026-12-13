# DEBUG-S9 — the fillet volume was drawn from a hash seed

Branch `task/debug-s9`, base `master @ ff786b2`.
Failing case: `aether-mcp::wp_s9_honesty::legit_polygon_extrusion_fillet_not_flagged`, expecting
`removed_fraction = 0.03046 ± 5e-3`.

## 1. Symptom

At the stock base the case is not "red", it is a **coin flip**. Twelve consecutive runs of the test,
no code change at all (`raw/red_baseline_runs.log`):

```
PASS=6 FAIL=6
run=1 ... FAILED ... got 0.03624
run=2 ... ok
run=3 ... ok
run=4 ... ok
run=5 ... FAILED ... got 0.03624
run=6 ... ok
run=7 ... ok
run=8 ... FAILED ... got 0.03624
run=9 ... FAILED ... got 0.03624
run=10 ... FAILED ... got 0.03624
run=11 ... ok
run=12 ... FAILED ... got 0.03624
```

Two values, nothing in between:

| branch | `volume_after_mm3` | `removed_fraction` | 9th bevel |
| --- | --- | --- | --- |
| expected | `11634.451736` | `0.03046236` | rejected |
| failure | `11565.074348` | `0.03624380` | accepted |

The prior round's `raw/probe_repeat.log` already showed the two values alternating *inside one
process* (iterations 2 and 6 hit `0.03046236`). `raw/probe_steps.log` shows the bevel order also
moving (`[1,9,2,4,7,8,3,5,6]` vs `[2,8,1,4,7,9,3,5,6]`), so the order is a *symptom*, not the cause.

## 2. Root cause

**`crates/aether-lang/src/sketch.rs:971` (at `ff786b2`): `for id in names.lines.values()`.**

`EntityNames` (`sketch.rs:622`) keys its entity tables by *name* in a `HashMap<String, usize>`, and
the profile extractor walked `.values()` of `names.circles` (`:928`), `names.arcs` (`:942`) and
`names.lines` (`:971`). `RandomState` reseeds **every map instance**, so the segment pool of one
sketch came out in a different order in almost every evaluation — including twice in the same
process.

The segment pool order decides the seed segment of the contour walk (`sketch.rs:1005`, `for seed in 0..segments.len()`), and the seed decides `points.push(chain[0].start())` — the **first vertex of the
emitted `SketchLoop::Polygon`**. A three-line sketch therefore produced the same triangle rotated by
0, 1 or 2 corners.

That rotation is geometrically invisible (`vertex_hash` and `face_hash` are order-invariant and never
changed) but it renumbers every downstream vertex, and that is enough to change the answer:

```
sketch (3 lines, HashMap order)
  → polygon start vertex rotates 0/1/2 corners        ← the only real degree of freedom
  → extrude_polygon_brep emits the prism in that order (ordered_vertex_hash flips, geometry identical)
  → brep.rs assigns edge ids from the renumbered vertices → classify_bevel_edges returns a different
    bevel order → healing.rs:490 `next_solid.is_watertight` sees a different BSP intermediate
  → the 9th bevel is rejected (11634.451736) or accepted (11565.074348)
```

Measured directly (`raw/probe_order16.log`, `AETHER_TRACE_FP`-free, printed from
`build_bevel_for_edge_ids`): the base prism (12000 mm³, 6 verts, 5 faces, 9 edges) is byte-identical
in `vh`/`fh` but takes exactly **three** `ordered_vertex_hash` values, which are the three rotations
of the same ring, and it produces exactly the three seed-rotations:

```
ovh=c45ae79449deb2c1  ["20/30/0","40/0/0","0/0/0", ...]   order=[4,7,1,2,8,9,3,5,6]  frac=0.03046236
ovh=5d2824e42aaa5735  ["0/0/0","20/30/0","40/0/0", ...]   order=[2,8,1,4,7,9,3,5,6]  frac=0.03624380
ovh=c9265df948e8df11  ["40/0/0","0/0/0","20/30/0", ...]   order=[1,9,2,4,7,8,3,5,6]  frac=0.03624380
```

So `is_watertight` is not itself hash-ordered: it is answering honestly about a solid whose *vertex
numbering* was drawn at random. The earlier hypothesis that `build_bevel_for_edge_ids` /
`is_watertight` iterate a `HashSet` is **wrong** — `brep.rs:1082` already sorts its edge keys, and
`classify_bevel_edges` only *probes* its `HashSet`. The only unranked set on the path is the sketch's
name table.

## 3. Fix

`crates/aether-lang/src/sketch.rs`, one private helper plus three call sites:

* `fn sorted_ids(table: &HashMap<String, usize>) -> Vec<usize>` — the table's solver ids in ascending
  order, with the reason written down.
* `extract_profile` now iterates `sorted_ids(&names.circles / &names.arcs / &names.lines)`.

Ascending id **is** declaration order (the solver hands ids out in source order, `sketch.rs:369`), so
the contour is anchored where the user wrote it instead of at a random corner. No public API changed,
no signature moved, nothing else touched. There is precedent in-tree for exactly this repair: the loop
*list* order was fixed the same way at `sketch.rs:1123`, and `exact_tessellator.rs:1381` sorts its
`HashMap` keys for the same reason.

Not done, deliberately: no retry-to-green, no fixed seed, no relaxed `is_watertight`, no skipped
bevel.

## 4. Proof

16 consecutive evaluations in one process (`crates/aether-mcp/tests/wp_s9_determinism.rs`, which is
the deleted `tmp_probe_s9.rs` turned into a permanent regression), before → after the fix:

```
$ grep -E "^iter=" raw/probe_order16.log | sed 's/.*frac=//' | sort | uniq -c
      8 0.03046236
      8 0.03624380

$ grep -E "^iter=" raw/probe_fix16.log | sed 's/.*frac=//' | sort | uniq -c
     16 0.03046236
```

Two independent processes (`raw/two_process_frac.log`):

```
procA determinism probe: before=12000.000000 after=11634.451736 frac=0.03046236
procB determinism probe: before=12000.000000 after=11634.451736 frac=0.03046236
```

Twelve runs of the real case with the fix (`raw/green_fixed_runs.log`): `PASS=12 FAIL=0`.

The committed regression (`wp_s9_determinism.rs`) also pins `before == 12000.0` and asserts that
sixteen *fresh* `McpWorkspaceState`s — sixteen fresh `RandomState` seeds — return a bit-identical
`(before, after)` pair.

## 5. Suites

| suite | command | result |
| --- | --- | --- |
| 1 | `cargo test -j 1 -p aether-mcp --no-default-features --test wp_s9_honesty` | `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s` |
| 2 | `cargo test -j 1 -p aether-mcp --no-default-features` | 11 binaries — `79 passed; 0 failed` |
| 3 | `cargo test -j 1 --workspace --no-default-features` | 163 binaries — `842 passed; 0 failed` |
| 4 | `cargo test -j 1 --workspace` | 163 binaries — `1066 passed; 0 failed` |

Every `test result` line from all four suites, verbatim and in order (338 lines, no `FAILED`):
`raw/all_test_result_lines.log`. The four suites' own logs are `raw/suite1_wp_s9_honesty.log`,
`raw/suite2_mcp_crate.log`, `raw/suite3_workspace_nodefault.log`,
`raw/suite4_workspace_default.log`. The driver is `raw/verify.sh`.

Operational note: suites 3 and 4 make the WP-21.1 tests rewrite
`docs/evidence/waves/WP-21.1/raw/wp_21_1_{detail,drawing}.dxf` as a test side effect. Both were
reverted before this commit; they are not part of DEBUG-S9.

## 6. Attribution

`git log -S "names.lines.values()"` points at one commit:

```
20e84ca fix(wp-20.2): sketch language honesty, full AST spans and pure-Rust solve_sketch_json
```

That is **Wave 2** (`WP-20.2`, `docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md:386`). The defect is
therefore not a Wave-3 mistake: it entered with the map-keyed `EntityNames` table, and the failing
test itself was written later, in `4aad691` (WP-S9 P1 review).

Wave 3 (`WP-18.3`, `WP-20.3`, `WP-21.1`) added nine fresh `HashMap`/`HashSet` instances across
`crates/` between `20e84ca` and `ff786b2` (`22fcb5b`, `656898f`, …). Each new instance takes a new
`RandomState`, which shifts which of the three rotations a later evaluation draws. That is exactly the
kind of change that can turn a previously lucky parity into an unlucky one.

**Conclusion: the determinism defect existed from Wave 2 on; Wave 3 only moved the condition under
which it shows.** The measured coin flip at the stock base (6/12) is the strongest statement of this:
no Wave-3 change can be blamed for a branch that the base itself takes half the time.

## 7. Files

* `crates/aether-lang/src/sketch.rs` — the fix (`sorted_ids`, three call sites).
* `crates/aether-mcp/tests/wp_s9_determinism.rs` — new regression; the same source must give the same
  solid sixteen times in one process and across processes.
* `docs/evidence/waves/DEBUG-S9/**` — this report, `proven_red.json`, `raw/`.

No change to `healing.rs`, `tessellator.rs`, `exact_tessellator.rs`, `brep.rs`, `hlr_drafting.rs`,
`aag.rs`, `autokernel` TNP, `Cargo.*`, `tools/gate_s/**` or the frontend.
