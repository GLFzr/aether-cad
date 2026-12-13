# DEBUG-S9 — independent review of the determinism fix

Reviewer: independent, no memory of the implementation. Only `git diff`, source, and live command
output were used. Worktree `G:/newcad/.worktrees/debug-s9`, branch `task/debug-s9`, base `ff786b2`,
reviewed HEAD `0250ef1`. All numbers below were produced by this review on this machine
(`CARGO_TARGET_DIR=G:/newcad/target/wt/debug-s9`, `RUST_TEST_THREADS=1`, `cargo -j 1`).

## 0. Verdict

**条件可信 (conditionally trustworthy).**

The determinism defect is genuinely fixed: the hash-ordered traversal is gone from all three entity
tables, and sixteen fresh `McpWorkspaceState`s in one process now return a **bit-identical** solid,
including the order-sensitive fingerprint. What holds the verdict back is not the fix but what the
green *means*: the branch the fix pins is the one where **one of the nine requested convex bevels is
absent**, and the untouched WP-S9 assertion at `wp_s9_honesty.rs:241` is calibrated on exactly that
incomplete fillet. See §7 (F1) — it must be recorded in the ledger before this is cited as "green".

## 1. Root cause — eliminated at all three sites

`git diff ff786b2..HEAD -- crates/aether-lang/src/sketch.rs` (the file is the only production change):

```diff
+fn sorted_ids(table: &HashMap<String, usize>) -> Vec<usize> {
+    let mut ids: Vec<usize> = table.values().copied().collect();
+    ids.sort_unstable();
+    ids
+}
...
-    for id in names.circles.values() {   -    for id in names.arcs.values() {   -    for id in names.lines.values() {
+    for id in sorted_ids(&names.circles) { +  for id in sorted_ids(&names.arcs) { +  for id in sorted_ids(&names.lines) {
```

* Three of three tables converted (`circles` :947, `arcs` :961, `lines` :990 at HEAD) — not one.
* Sort key is the **solver id** (`usize`), and ids are handed out in `items` order in
  `solve_sketch_items` (`sketch.rs:349-431`), i.e. ascending id **is** source declaration order.
  `sorted_ids` collects `values()` and immediately sorts, so no `HashMap` order survives it.
* The remaining loops on the extraction path are index-based: the contour seed is
  `for seed in 0..segments.len()` (:1005) and candidates are scanned `for candidate in 0..segments.len()`
  (:1019); loop ordering is `loops.sort_by(area desc, representative_point)` (:1127). All deterministic
  once the pool order is.

## 2. Residual unordered traversals — 0 that affect numbering

Searched the whole file and the extraction path (`crates/aether-math/src/sketch_solver.rs`,
`crates/aether-kernel/src/{brep,healing,tessellator,exact_tessellator}.rs`):

| site | verdict |
| --- | --- |
| `EntityNames::{points,lines,circles,arcs}` iteration | gone (all three sites sorted); `points` output was already a `Vec` in declaration order (:437) |
| `curve_names()` :677 — `circles.keys().chain(arcs.keys())`, unsorted | **only** feeds the error text "'{name}' is not a circle or an arc (known curves: …)" (:672). No consumer and no test asserts that order; it cannot reach a vertex or edge id. Recorded as cosmetic, not blocking. |
| `declared_names()` :511 | sorts (:518). |
| `SketchSections::profiles()` — a `HashMap` accessor | no caller anywhere (`grep -rn "\.profiles()"` → 0 hits), so nothing iterates it. |
| `crates/aether-math/src/sketch_solver.rs` | **zero** `HashMap`/`HashSet`/`BTreeMap` in the whole file; the solve is pure `Vec` + index. |
| `brep.rs:1082` edge-id assignment | `edge_adj.keys()` → `sorted_keys.sort()` before numbering. |
| `classify_bevel_edges` | its `HashSet` is only probed with `contains` (:417-418); iteration is over `solid.edges` (a `Vec`). |

Empirical corroboration, stronger than the grep: the **order-sensitive** fingerprint of the finished
solid is 16/16 identical (§4). If any hash order still influenced the emitted body, sixteen fresh maps
would not agree.

## 3. Geometry — unchanged for the section, and that is the precise claim

`vertex_hash`/`face_hash` are computed over **sorted** triples (`brep.rs:1672-1699`,
`ordered_vertex_hash` is the order-sensitive one), so they are order-invariant by construction. That
makes them unable to detect a rotation — which is exactly why this defect was invisible to them.

Measured (three declarations of the *same* triangle whose line order rotates — this reproduces the
three segment-pool orders the old `HashMap` produced):

| source | extrude `faces` | extrude order-invariant hash | extrude order-sensitive hash |
| --- | --- | --- | --- |
| rot0 (e0,e1,e2) | 5 | `0e650dc165658945` | `8f6eacbb28847605` |
| rot1 (e1,e2,e0) | 5 | `0e650dc165658945` | `c4885039e9ac9785` |
| rot2 (e2,e0,e1) | 5 | `0e650dc165658945` | `b390d4b5e5f85a45` |

So: the **extruded section is geometrically identical** and only renumbered — the fix changes no
geometry there, and the pre-fix output was one of these three, so the section fingerprint is unchanged
before → after. The commit message's "the rotation is geometrically invisible" is true **of the
section only**; the finished fillet is not rotation-invariant (§7), and the report should say so (§7 F1).

## 4. Determinism — measured, not argued

**Same process, 16 fresh `McpWorkspaceState`s** (`crates/aether-mcp/tests/wp_s9_determinism.rs`,
`--nocapture`; the test evaluates once and then 16 more times):

```
determinism probe: before=12000.000000 after=11634.451736 frac=0.03046236
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s
```

An independent probe (temporary, deleted before this commit) printed the full state per evaluation —
16/16 lines byte-identical, not merely the volume:

```
PROBE src=rot0 i=00 before=12000.000000 after=11634.451736 frac=0.03046236 geom=937e66b7dc8f9624 ord=70cef073dbda35ba emult=ac7cff3dcd15c20c eid=c2ce785b6b4286b5 nv=1302 ne=230 X_geom=0e650dc165658945 X_ord=8f6eacbb28847605
  ... i=01 .. i=15 identical to i=00 ...
```

`nv` is the tessellated vertex count, `ne` the edge count, `ord` the order-sensitive vertex hash, `eid`
the `edge_id → midpoint` map. All constant across 16 fresh maps.

**Two independent processes** (separate `cargo test` invocations, `task/debug-s9`, `wp_s9_determinism`):

```
procA determinism probe: before=12000.000000 after=11634.451736 frac=0.03046236
procB determinism probe: before=12000.000000 after=11634.451736 frac=0.03046236
```
`diff` of the two lines → empty.

**Pre-fix reproduction** (review method: reverse-applied the `sketch.rs` hunks to reach the `ff786b2`
content, same toolchain, same target dir, then restored the file; `git status` clean afterwards):

* One process, 16 samples on the *same* source — the coin flip is inside the process, as claimed:

  ```
  12 PROBE src=rot0 after=11565.074348 frac=0.03624380
   4 PROBE src=rot0 after=11634.451736 frac=0.03046236
  ```
* Twelve separate processes of the real test: **PASS=4 FAIL=8** (the implementer's log says 6/12; same
  phenomenon, different draw). The failing assertion is always the same one:

  ```
  thread 'legit_polygon_extrusion_fillet_not_flagged' panicked at crates\aether-mcp\tests\wp_s9_honesty.rs:241:5:
  the legal triangle fillet removes ~3.04% (got 0.03624); if this changed the regression no longer covers P1
  ```

`proven_red.json` / `raw/*.log` in this directory agree with these observations.

## 5. Criterion not softened — code-level checklist

| check | result | evidence |
| --- | --- | --- |
| `wp_s9_honesty.rs` assertions touched | **no** — 0 lines changed | file absent from `git diff --name-only ff786b2..HEAD -- crates/` |
| any existing test assertion deleted | **no** | test diff is one new file: `78 added / 0 deleted` (`wp_s9_determinism.rs`) |
| `is_watertight` relaxed | **no** | `git diff ff786b2..HEAD -- crates/ \| grep -c is_watertight` → 0 |
| retry until green | **no** | no retry/`loop {` in the diff; the new test asserts equality 16×, retrying cannot help |
| fixed RNG seed | **no** | `RandomState` appears only in comments (`sketch.rs:688`, test doc) |
| 9th bevel skipped in code | **no code skips it** | no bevel/selector/healing change; only the pool order moved |
| only 2 production/test files touched | yes | `crates/aether-lang/src/sketch.rs`, `crates/aether-mcp/tests/wp_s9_determinism.rs` |

Pre-existing diagnostic unchanged: the kernel's `Watertight warning on 'fillet' … tri_boundary=3`
(`brep.rs:1174-1177`) fires once per evaluation both before and after the fix (16/16 pre-fix, 17/17
post-fix). It is not introduced or silenced here.

## 6. Gates — rerun by this review

| # | command | result |
| --- | --- | --- |
| 1 | `cargo test -j 1 -p aether-mcp --no-default-features --test wp_s9_honesty` | `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s` |
| 2 | `cargo test -j 1 -p aether-mcp --no-default-features` | 11 binaries — `79 passed; 0 failed` |
| 3 | `cargo test -j 1 --workspace --no-default-features` | 163 binaries — `842 passed; 0 failed` |
| 4 | `cargo test -j 1 --workspace` | 163 binaries — `1066 passed; 0 failed` |

Every one of the 338 `test result` lines is `ok`; `grep -c FAILED` is 0 in all four logs. These match
`REPORT.md` §5 exactly. Suites 3/4 do rewrite
`docs/evidence/waves/WP-21.1/raw/wp_21_1_{detail,drawing}.dxf` as a test side effect (reproduced here);
both were reverted before this commit, so they are not part of it.

## 7. Findings

### F1 (must be recorded) — the pinned branch is a fillet with 8 of 9 requested bevels

The request is `fillet(target = edges(convex), radius = 2mm)` on a triangular prism: 9 convex edges.
An independent probe counted the resulting R2 cylindrical faces at HEAD:

| declaration order | fillet faces | R2 cylindrical faces | Σ R2 area | tessellated verts | `removed_fraction` | audit says |
| --- | --- | --- | --- | --- | --- | --- |
| rot0 (the one the fix produces) | 13 | **8** | 746.6244 | 1302 | 0.03046236 | `verified`, R2, span pass |
| rot1 | 14 | **9** | 802.9289 | 1662 | 0.03624380 | `verified`, R2, span pass |
| rot2 | 14 | **9** | 802.9289 | 1692 | 0.03624380 | `verified`, R2, span pass |

The *input* solid is geometrically identical in all three cases (§3), so 9 bevels are attainable for
this geometry and the 8-bevel body is a defect, not a legitimate outcome. The audit cannot see it:
`status=verified`, `radius_identity=pass`, `contact_span=pass`, `measured=2.0` in **all three**, and no
warning beyond `WARN_FILLET_BBOX_SHRINK`.

Consequence for the acceptance case: `wp_s9_honesty.rs:241` requires `removed_fraction ≈ 0.03046 ± 5e-3`
— i.e. it **accepts the 8-bevel body and rejects the complete 9-bevel one** (pre-fix that is exactly
the red line quoted in §4). The fix does not soften that assertion; it makes the engine always produce
the body the assertion was calibrated on. So "green" here means *deterministically reproduces the
incomplete fillet*, not *the fillet is complete*. `REPORT.md` §1 is transparent about it (it labels the
expected branch "9th bevel rejected"), but §3's "Not done, deliberately: … no skipped bevel" contradicts
§1 and must not enter the ledger as written.

### F2 (follow-up) — the new regression pins the same constant

`wp_s9_determinism.rs:74` also asserts `(removed_fraction - 0.03046).abs() < 5e-3`. When the kernel's
numbering sensitivity is fixed (a reorder-free fillet would yield 9 bevels = 0.03624), **both** tests go
red. The follow-up must update both constants to the complete-fillet value; relaxing them would re-open
the very false-positive this case exists to prevent.

## 8. Attribution — `20e84ca` holds; the "nine instances" claim holds too

```
$ git log -S "names.lines.values()" -- crates/aether-lang/src/sketch.rs
20e84ca fix(wp-20.2): sketch language honesty, full AST spans and pure-Rust solve_sketch_json
0250ef1 fix(debug-s9): the sketch contour no longer starts at a hash-chosen corner
```

One introduction, one removal. Wave 2 (`WP-20.2`) introduced the map-keyed walk; Wave 3 wrote **zero
commits** touching `sketch.rs` (`git log 20e84ca..ff786b2 -- crates/aether-lang/src/sketch.rs` → 0),
which is the decisive part of "Wave 3 only moved the condition". The secondary claim is also exact:
`git diff 20e84ca..ff786b2` adds **9** `HashMap/HashSet` construction sites (`HashMap::new` /
`HashSet::new` / `Default::default()` for those types), each taking a fresh `RandomState`. Since the
defect is reproducible at the base itself (§4: 12/16 and 4/8 without any Wave-3 change applied), the
defect is not a Wave-3 mistake.

## 9. Process notes

* `master` already carries this work as the merge commit `2f56ff2` (`parents=ff786b2 0250ef1`); its tree
  for the touched paths is identical to `0250ef1` (`git diff 0250ef1 2f56ff2 -- <paths>` → empty). This
  `REVIEW.md` is committed on `task/debug-s9` **after** that merge, so master needs a follow-up merge to
  carry the review record.
* Review probes were temporary (`crates/aether-mcp/tests/zz_s9_probe.rs`) and deleted; the pre-fix
  reproduction restored `sketch.rs` via `git checkout --`. `git status` was clean at commit time.

## 10. Conditions of the verdict

1. The ledger entry must record that the deterministic outcome is the **8-of-9-bevel** fillet
   (0.03046236, 13 faces, 1302 verts), and `REPORT.md` §3's "no skipped bevel" must be corrected to
   match §1.
2. F2 must be filed as a follow-up with both constants named, so nobody "fixes" a future red by
   loosening them.
3. Code-wise: **no blockers**. The determinism defect this task exists to fix is fixed.
