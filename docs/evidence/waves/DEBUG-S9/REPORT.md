# DEBUG-S9 — the fillet volume was drawn from a hash seed

Branch `task/debug-s9`, base `master @ ff786b2`.
Failing case: `aether-mcp::wp_s9_honesty::legit_polygon_extrusion_fillet_not_flagged`, expecting
`removed_fraction = 0.03046 ± 5e-3`.

**Scope of this wave, stated up front:** DEBUG-S9 fixed a *determinism* defect. It did **not** fix the
*capability* defect underneath it, and this report no longer pretends otherwise. The flaky branch is
now the only branch, and that branch is missing a bevel. §5 states the open defect (`OPEN-BEVEL-01`)
and why it is still open.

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

| branch | `volume_after_mm3` | `removed_fraction` | blends on the body | faces |
| --- | --- | --- | --- | --- |
| **A** — what `wp_s9_honesty.rs:242` pins | `11634.451736` | `0.03046236` | **8 of 9** | 13 |
| **B** — the complete body | `11565.074348` | `0.03624380` | 9 of 9 | 14 |

The test asserts `(removed_fraction - 0.03046).abs() < 5e-3`, whose upper edge is `0.03546` — so branch
B fails it. **The pinned constant is the incomplete body.** Branch B is the body the request actually
asks for (`edges(convex)` on 9 convex edges, R2 on all of them); branch A is missing one blend.
Determinism was bought on branch A, so the expectation now needs to be read as "the incomplete body,
reproducibly" — see §5 for what unblocks the constant change.

The prior round's `raw/probe_repeat.log` already showed the two values alternating *inside one
process* (iterations 2 and 6 hit `0.03046236`). `raw/probe_steps.log` shows the bevel order also
moving (`[1,9,2,4,7,8,3,5,6]` vs `[2,8,1,4,7,9,3,5,6]`), so the order is a *symptom*, not the cause.

## 2. Root cause of the flakiness

**`crates/aether-lang/src/sketch.rs:971` (at `ff786b2`): `for id in names.lines.values()`.**

`EntityNames` (`sketch.rs:622`) keys its entity tables by *name* in a `HashMap<String, usize>`, and
the profile extractor walked `.values()` of `names.circles` (`:928`), `names.arcs` (`:942`) and
`names.lines` (`:971`). `RandomState` reseeds **every map instance**, so the segment pool of one
sketch came out in a different order in almost every evaluation — including twice in the same
process.

The segment pool order decides the seed segment of the contour walk (`sketch.rs:1005`, `for seed in
0..segments.len()`), and the seed decides `points.push(chain[0].start())` — the **first vertex of the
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
  → branch A (a bevel dropped) or branch B (all nine applied)
```

Measured directly (`raw/probe_order16.log`, printed from `build_bevel_for_edge_ids`): the base prism
(12000 mm³, 6 verts, 5 faces, 9 edges) is identical in `vh`/`fh` but takes exactly **three**
`ordered_vertex_hash` values — the three rotations of the same ring — and they produce exactly the
three seed-rotations:

```
ovh=c45ae79449deb2c1  ["20/30/0","40/0/0","0/0/0", ...]   order=[4,7,1,2,8,9,3,5,6]  frac=0.03046236
ovh=5d2824e42aaa5735  ["0/0/0","20/30/0","40/0/0", ...]   order=[2,8,1,4,7,9,3,5,6]  frac=0.03624380
ovh=c9265df948e8df11  ["40/0/0","0/0/0","20/30/0", ...]   order=[1,9,2,4,7,8,3,5,6]  frac=0.03624380
```

`is_watertight` is not itself hash-ordered: it is answering honestly about a solid whose *vertex
numbering* was drawn at random. The earlier hypothesis that `build_bevel_for_edge_ids` /
`is_watertight` iterate a `HashSet` is **wrong** — `brep.rs:1082` already sorts its edge keys, and
`classify_bevel_edges` only *probes* its `HashSet`. The only unranked set on the path is the sketch's
name table.

## 3. What the fix does — and what it does not do

`crates/aether-lang/src/sketch.rs`, one private helper plus three call sites:

* `fn sorted_ids(table: &HashMap<String, usize>) -> Vec<usize>` — the table's solver ids in ascending
  order, with the reason written down.
* `extract_profile` now iterates `sorted_ids(&names.circles / &names.arcs / &names.lines)`.

Ascending id **is** declaration order (the solver hands ids out in source order, `sketch.rs:369`), so
the contour is anchored where the user wrote it instead of at a random corner. No public API changed,
no signature moved, nothing else touched. There is precedent in-tree for exactly this repair: the loop
*list* order was fixed the same way at `sketch.rs:1123`, and `exact_tessellator.rs:1381` sorts its
`HashMap` keys for the same reason.

**The fix does not make the ninth bevel succeed.** After it, the same source reproducibly produces
**branch A**: 9 convex edges are selected, 9 cutters are attempted, one cut is rejected by the
watertight gate, and the delivered body keeps **8 R2 blends on 13 faces**. The defect that used to be
intermittent is now constant. That is an honest trade — a random result is not a bug you can reason
about — but it is not a correctness fix, and nothing in this wave reused a retry, a fixed seed, a
relaxed `is_watertight` or a skipped edge to get there.

Determinism claim (proved, §4): one input, one output — same process, across processes, across
repeated runs.
Correctness claim (not made here): the output is the body the request asked for. It is not; see §5.

## 4. Proof of determinism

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
`(before, after)` pair. What that test proves is stability, not completeness: both branches would
satisfy it, as long as only one of them ever occurred.

## 5. `OPEN-BEVEL-01` — the ninth bevel is still dropped, and this is tracked

### 5.1 What the delivered body is

Measured on the fixed build (`crates/aether-mcp/tests/wp_s9_open_bevel_01.rs`, which prints it):

```
OPEN-BEVEL-01: faces=13 r2_blends=8 of 9 selected, blend_area=746.624 mm^2, mesh_verts=1302
```

| | delivered (branch A) | complete (branch B) |
| --- | --- | --- |
| selected convex edges | 9 | 9 |
| R2 blend faces | **8** | 9 |
| faces | 13 (5 planar + 8) | 14 (5 planar + 9) |
| blend-face area | 746.62 mm² | ~802.93 mm² |
| tessellation vertices | 1302 | 1662 / 1692 |
| `removed_fraction` | 0.03046236 | 0.03624380 |

Branch B's row is the reviewer's audit of that branch; this wave's own `raw/fp/r2.fp` independently
records `f=14` for it, and `raw/red_baseline_runs.log` records its `0.03624`.

### 5.2 Why the ninth cut is rejected

`raw/fp/run1.log` is the fixed ordering (`[4,7,1,2,8,9,3,5,6]`) traced with `AETHER_TRACE_FP`. It
shows **nine** booleans issued and exactly **one** rejection:

```
[fp] in  ... base[vol=1.17038291234394655e4 v=163 f=12 e=173 wt=true ...] tool[vol=2.08945930698307023e2 ...]
Watertight warning on 'fillet': tri_boundary=3, tri_non_manifold=0, tri_misoriented=0,
    poly_boundary=3, poly_non_manifold=0, signed_vol=11634.45, 13 faces, 223 verts
[fp] out ... vol=1.16344471714381962e4 v=223 f=13 e=236 wt=false
[fp] in  ... base[vol=1.17038291234394655e4 v=163 f=12 e=173 wt=true ...] tool[vol=2.08945930698306796e2 ...]
[fp] out ... vol=1.16344517358148460e4 v=219 f=13 wt=true
```

The two attempts share the **same base** and their cutters differ by `2.3e-13` mm³ in volume — the
13th significant digit. They are mirror twins: the same nominal cut on the two symmetric sides of the
prism. One triangulates into a mesh with **3 boundary triangle edges** (a three-edge hole) and is
rejected; its mirror is watertight and is accepted.

**Judgement:** the gate is not being over-strict — it reports the mesh it was handed, and that mesh
really had a hole (`tri_boundary=3`). The defect is one level down: the BSP/ear-clip triangulation of
a *mirror-symmetric* cut closes cleanly on one side and leaves a three-edge hole on the other. A
genuinely impossible fillet would fail on both sides; this one fails on exactly one, which is the
signature of a numerical asymmetry, not of geometry the fillet cannot reach. So the answer to "is it
really not watertight, or is the verdict too strict?" is: **the verdict is correct about a mesh that
should not have had a hole.** Where the hole comes from (`brep.rs` ear-clip fallback / fan-anchor
choice on the mirrored side) is `OPEN-BEVEL-01`'s open question and belongs to the package that owns
the boolean, not to this one — `is_watertight` was left untouched here, on purpose.

A second, independent gap belongs to the same id: the audit still reports the step as
`verified` (`radius_identity=pass`, `measured_radius_mm=2.0`) while one requested blend is missing.
Nothing compares the produced blend count against the selection, so the missing bevel is invisible to
the honesty surface. `wp_s9_open_bevel_01.rs` asserts that gap explicitly.

### 5.3 The tripwire

`crates/aether-mcp/tests/wp_s9_open_bevel_01.rs::ninth_bevel_is_still_dropped_and_that_is_tracked`
asserts the *defective* state on purpose — 8 of 9 blends, 13 faces, 746.62 mm² of blend area, and
`removed_fraction` in the 0.03046 branch — and documents that **on the day the ninth blend is
applied this test must fail**. When it does:

1. re-pin its bands to the complete body (14 faces, 9 blends, ~802.93 mm², `0.03624`);
2. change `wp_s9_honesty.rs:242` from `0.03046` to the complete value — **a constant change, never a
   wider interval**;
3. close `OPEN-BEVEL-01` in the report that lands the fix.

The observation "9 cuts issued, 1 rejected, and the rejection is the mirror twin of an accepted cut"
is evidenced by `raw/fp/run1.log` (§5.2), not asserted in the test: the kernel's per-edge accept/
reject decisions are not on the MCP surface. What the test *can* see — the count, the faces, the area,
the volume and the audit record — is asserted; the per-cut trace is `not_covered` by the test itself
and covered by the evidence file instead.

## 6. Suites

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

## 7. Attribution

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
no Wave-3 change can be blamed for a branch that the base itself takes half the time. The separate
`OPEN-BEVEL-01` capability defect is older than both — it is a property of the boolean, not of the
sketch table.

## 8. Files

* `crates/aether-lang/src/sketch.rs` — the determinism fix (`sorted_ids`, three call sites).
* `crates/aether-mcp/tests/wp_s9_determinism.rs` — the same source must give the same solid sixteen
  times in one process and across processes.
* `crates/aether-mcp/tests/wp_s9_open_bevel_01.rs` — the `OPEN-BEVEL-01` tripwire described in §5.3.
* `docs/evidence/waves/DEBUG-S9/**` — this report, `proven_red.json`, `raw/`.

No change to `healing.rs`, `tessellator.rs`, `exact_tessellator.rs`, `brep.rs`, `hlr_drafting.rs`,
`aag.rs`, `autokernel` TNP, `Cargo.*`, `tools/gate_s/**` or the frontend. `wp_s9_honesty.rs`'s
assertions are untouched — including the `0.03046` expectation that §5 now flags as pinning an
incomplete body.
