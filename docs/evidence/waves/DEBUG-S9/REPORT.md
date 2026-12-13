# DEBUG-S9 — the fillet volume was drawn from a hash seed

Branch `task/debug-s9`, base `master @ ff786b2`.
Failing case: `aether-mcp::wp_s9_honesty::legit_polygon_extrusion_fillet_not_flagged`, expecting
`removed_fraction = 0.03046 ± 5e-3`.

**Two scopes, stated up front.**

* DEBUG-S9 fixed a **determinism** defect in the sketch front-end (§2, §4). That fix is
  backend-independent and is proved.
* Underneath it sat a **capability** defect, `OPEN-BEVEL-01` (§5). It is **analytic-backend only**:
  the product default build (OCCT) applies all nine requested blends; the analytic library path drops
  one. The determinism fix did not touch it, and could not.

## 1. Symptom (analytic build)

At the stock base the case is not "red", it is a **coin flip**. Twelve consecutive runs of the test
on the analytic build, no code change at all (`raw/red_baseline_runs.log`):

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

Two values, nothing in between (analytic backend):

| branch | `volume_after_mm3` | `removed_fraction` | blends | faces |
| --- | --- | --- | --- | --- |
| **A** — what `wp_s9_honesty.rs:242` pins | `11634.451736` | `0.03046236` | **8 of 9** | 13 |
| **B** — the complete analytic body | `11565.074348` | `0.03624380` | 9 of 9 | 14 |

The test asserts `(removed_fraction - 0.03046).abs() < 5e-3`, whose upper edge is `0.03546` — so on
the analytic build branch B fails it. Branch A is the body that build delivers. §5 is what that means
and §5.2 is why the constant cannot be read as a cross-backend invariant.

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
  → analytic branch A (a bevel dropped) or branch B (all nine applied)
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

The K6 cost, stated plainly: the analytic build now reproducibly produces **branch A** — 9 convex
edges selected, 9 cutters attempted, one cut rejected by the watertight gate, **8 R2 blends on 13
faces**. A defect that used to be intermittent is now constant. That is an honest trade (a random
result is not a bug you can reason about) but it is not a correctness fix, and no retry, fixed seed,
relaxed `is_watertight` or skipped edge was used to get there. The OCCT build was never on branch A
and is unaffected by all of this — §5.1.

Determinism claim (proved, §4): one input, one output — same process, across processes, across
repeated runs — on the analytic build, and the same holds on OCCT.
Correctness claim for the analytic backend: **not made.** See §5.

## 4. Proof of determinism

16 consecutive evaluations in one process (`crates/aether-mcp/tests/wp_s9_determinism.rs`, which is
the deleted `tmp_probe_s9.rs` turned into a permanent regression), analytic build, before → after the
fix:

```
$ grep -E "^iter=" raw/probe_order16.log | sed 's/.*frac=//' | sort | uniq -c
      8 0.03046236
      8 0.03624380

$ grep -E "^iter=" raw/probe_fix16.log | sed 's/.*frac=//' | sort | uniq -c
     16 0.03046236
```

Two independent processes, analytic build (`raw/two_process_frac.log`):

```
procA determinism probe: before=12000.000000 after=11634.451736 frac=0.03046236
procB determinism probe: before=12000.000000 after=11634.451736 frac=0.03046236
```

Twelve runs of the real case with the fix (`raw/green_fixed_runs.log`): `PASS=12 FAIL=0`.

The same regression on the product build:

```
$ cargo test -j 1 -p aether-mcp --features occt --test wp_s9_determinism -- --nocapture
determinism probe: before=12000.000000 after=11659.099729 frac=0.02840836
test result: ok. 1 passed
```

Note the different `after`: the two backends do not produce the same solid (§5.1), which is exactly
why §5.2 matters. What the test proves on each build is stability, not completeness.

## 5. `OPEN-BEVEL-01` — an **analytic-backend** capability defect

### 5.1 The two backends, measured

`edges(convex)` selects 9 convex edges and the fillet asks for R2 on all of them. What the body
actually gets depends on which kernel built it
(`crates/aether-mcp/tests/wp_s9_open_bevel_01.rs` prints these lines):

```
OPEN-BEVEL-01: build=analytic faces=13 r2_blends=8 of 9 selected, blend_area=746.624 mm^2, mesh_verts=1302, frac=0.03046236
OPEN-BEVEL-01: build=occt     faces=20 r2_blends=9 of 9 selected, blend_area=773.855 mm^2, mesh_verts=1686, frac=0.02840836
```

| build | command | R2 blends | faces | blend area | mesh verts | `volume_after` | `removed_fraction` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **analytic** (library path) | `--no-default-features` | **8 of 9** | 13 | 746.624 mm² | 1302 | 11634.451736 | 0.03046236 |
| **OCCT** (product default) | `--features occt` | **9 of 9** | 20 | 773.855 mm² | 1686 | 11659.099729 | 0.02840836 |

So the defect is **scoped to the analytic backend**. The product default applies all nine requested
blends and is not affected; the analytic path is the library-level fallback, and its residual is
disclosed per item here rather than smoothed over.

**CAPABILITY_SCOPE reading:** the product claim ("R2 on every convex edge of a polygonal extrusion")
holds on the shipped OCCT path and does **not** hold on the analytic path. Anything that consumes the
analytic backend (tests with `--no-default-features`, embedded/library users, and every budget that
runs the kernel without OCCT) inherits the 8-of-9 body. Since a `--workspace` build unifies features
and turns `occt` on for `aether-mcp`, the analytic body only appears in deliberately analytic runs —
which is why this surfaced as a gate red on the tripwire and not in production.

### 5.2 Why the ninth cut is rejected — and is `0.03046` a cross-backend invariant?

**Why it is rejected (analytic).** `raw/fp/run1.log` is the fixed ordering
(`[4,7,1,2,8,9,3,5,6]`) traced with `AETHER_TRACE_FP`: **nine** booleans issued, exactly **one**
rejection.

```
[fp] in  ... base[vol=1.17038291234394655e4 v=163 f=12 e=173 wt=true ...] tool[vol=2.08945930698307023e2 ...]
Watertight warning on 'fillet': tri_boundary=3, tri_non_manifold=0, tri_misoriented=0,
    poly_boundary=3, poly_non_manifold=0, signed_vol=11634.45, 13 faces, 223 verts
[fp] out ... vol=1.16344471714381962e4 v=223 f=13 e=236 wt=false
[fp] in  ... base[vol=1.17038291234394655e4 v=163 f=12 e=173 wt=true ...] tool[vol=2.08945930698306796e2 ...]
[fp] out ... vol=1.16344517358148460e4 v=219 f=13 wt=true
```

The two attempts share the **same base**, and their cutters differ by `2.3e-13` mm³ — the 13th
significant digit. They are mirror twins: the same nominal cut on the two symmetric sides of the
prism. One triangulates into a mesh with **3 boundary triangle edges** (a three-edge hole) and is
rejected; its mirror is watertight and is accepted.

*Judgement:* the gate is not being over-strict — it reports the mesh it was handed, and that mesh
really had a hole (`tri_boundary=3`). The defect is one level down: the analytic BSP/ear-clip
triangulation of a *mirror-symmetric* cut closes cleanly on one side and leaves a three-edge hole on
the other. A genuinely infeasible fillet would fail on both sides; this one fails on exactly one,
which is the signature of a numerical asymmetry, not of unreachable geometry. So: **the verdict is
correct about a mesh that should not have had a hole.** Where the hole comes from (`brep.rs` ear-clip
fallback / fan-anchor choice on the mirrored side) is `OPEN-BEVEL-01`'s open question, and it belongs
to the package that owns the analytic boolean — `is_watertight` was deliberately left untouched here.
The OCCT path is unaffected because it does not route this operation through that boolean.

**Is `0.03046` a cross-backend invariant? No.** Measured, both builds:

| build | `wp_s9_honesty` result | actual `removed_fraction` | distance from `0.03046` | band |
| --- | --- | --- | --- | --- |
| analytic | `9 passed` | `0.03046236` | `0.0000024` | ±5e-3 |
| OCCT | `9 passed` | `0.02840836` | `0.00205` | ±5e-3 |

The constant **exactly equals the incomplete analytic body** and merely *tolerates* the complete OCCT
body (it sits 41 % of the way to the band edge). So the assertion passes on both backends while pinning
**two different solids**: analytic's 8-blend body (11634.451736) and OCCT's 9-blend body
(11659.099729). It is a coincidence of tolerance, not an invariant, and the next person must not read
it as one — which is why `wp_s9_open_bevel_01.rs` asserts a per-backend `removed_fraction` with a
`5e-4` band instead of reusing this one. Making `wp_s9_honesty` genuinely cross-backend would need
either a per-build expectation or a backend-independent quantity; neither is in this wave's scope,
and the honest short form is: **one constant, two bodies, disclosed.**

A second, backend-independent gap belongs to the same id: the audit reports the step as `verified`
(`radius_identity=pass`, `measured_radius_mm=2.0`) on **both** builds while on analytic one requested
blend is missing. Nothing compares the produced blend count against the selection, so the missing
bevel is invisible to the honesty surface. `wp_s9_open_bevel_01.rs` asserts that gap on both builds.

### 5.3 The tripwire, per build

`crates/aether-mcp/tests/wp_s9_open_bevel_01.rs::ninth_bevel_is_still_dropped_and_that_is_tracked` is
build-aware; each branch makes real assertions, neither returns early:

| build | the branch asserts |
| --- | --- |
| `--features occt` | 9 of 9 blends, 20 faces, 773.855 mm², 1686 verts, `removed_fraction = 0.02840836 ± 5e-4`, and that the feature-scoped selector **refuses** (`FromFeature is not supported by the OCCT backend`, contract D7.1) instead of inventing a face set |
| `--no-default-features` | 8 of 9 blends (i.e. `OPEN-BEVEL-01` is OPEN), 13 faces, 746.626 mm², 1302 verts, `removed_fraction = 0.03046236 ± 5e-4`, and that the selector agrees with the snapshot (8 faces) |

Consequences, written into the test's own docs so the next person cannot miss them:

* on OCCT the branch asserts the defect is **absent** — it fails if the product path ever regresses;
* on analytic the branch asserts the defect is **present** — it is expected to go **red** the day the
  analytic boolean stops losing the ninth bevel. When that happens, re-pin this branch to the
  complete body and change `wp_s9_honesty.rs:242` from `0.03046` to the complete value — **a constant
  change, never a wider interval** — and close `OPEN-BEVEL-01`.

## 6. Suites

Determinism fix (run before the tripwire existed, analytic build):

| suite | command | result |
| --- | --- | --- |
| 1 | `cargo test -j 1 -p aether-mcp --no-default-features --test wp_s9_honesty` | `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s` |
| 2 | `cargo test -j 1 -p aether-mcp --no-default-features` | 11 binaries — `79 passed; 0 failed` |
| 3 | `cargo test -j 1 --workspace --no-default-features` | 163 binaries — `842 passed; 0 failed` |
| 4 | `cargo test -j 1 --workspace` | 163 binaries — `1066 passed; 0 failed` |

Every `test result` line from those four, verbatim and in order (338 lines, no `FAILED`):
`raw/all_test_result_lines.log`.

After the tripwire was added, both builds of the owning crate were re-run (this is where the gate went
red):

| suite | command | result |
| --- | --- | --- |
| 5 | `cargo test -j 1 -p aether-mcp --features occt` | 12 binaries — `85 passed; 0 failed` (`raw/suite5_mcp_crate_occt.log`) |
| — | `cargo test -j 1 -p aether-mcp --features occt --test wp_s9_honesty` | `9 passed` |
| — | `cargo test -j 1 -p aether-mcp --features occt --test wp_s9_open_bevel_01` | `1 passed` (OCCT branch) |
| — | `cargo test -j 1 -p aether-mcp --no-default-features --test wp_s9_open_bevel_01` | `1 passed` (analytic branch) |
| — | `cargo test -j 1 -p aether-mcp --test wp_s9_open_bevel_01` (default features) | `1 passed` (analytic branch: `occt` is opt-in, not default) |

**Not re-run after the tripwire:** suites 3 and 4 (full workspace, ~45 min). They are green as of the
determinism fix; the tripwire is the only file that changed since, and it is covered on both builds by
suite 5 and the four targeted runs above. Said plainly rather than implied.

Operational note: suites 3 and 4 make the WP-21.1 tests rewrite
`docs/evidence/waves/WP-21.1/raw/wp_21_1_{detail,drawing}.dxf` as a test side effect. Both were
reverted; they are not part of DEBUG-S9.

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
no Wave-3 change can be blamed for a branch that the base itself takes half the time. `OPEN-BEVEL-01`
is older than both and is not a regression at any wave — it is a property of the analytic boolean.

## 8. Files

* `crates/aether-lang/src/sketch.rs` — the determinism fix (`sorted_ids`, three call sites).
* `crates/aether-mcp/tests/wp_s9_determinism.rs` — the same source must give the same solid sixteen
  times in one process and across processes.
* `crates/aether-mcp/tests/wp_s9_open_bevel_01.rs` — the build-aware `OPEN-BEVEL-01` tripwire (§5.3).
* `docs/evidence/waves/DEBUG-S9/**` — this report, `proven_red.json`, `raw/`.

No change to `healing.rs`, `tessellator.rs`, `exact_tessellator.rs`, `brep.rs`, `hlr_drafting.rs`,
`aag.rs`, `autokernel` TNP, `Cargo.*`, `tools/gate_s/**` or the frontend. `wp_s9_honesty.rs`'s
assertions are untouched — including the `0.03046` expectation that §5.2 now documents as
analytic-shaped rather than cross-backend.
