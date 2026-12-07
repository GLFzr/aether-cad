# Gate-S acceptance instrument (`tools/gate_s/`)

> Owner: WP0.2 (gate-build; v2 rework by gate-fix; v3 build-semantics refreeze) ·
> **frozen v1**: `bd767e2` / tag `gate-s/baseline` (historical) · **frozen v2**:
> tag `gate-s/baseline-v2`, see `docs/evidence/gate_s/FREEZE.md` · **frozen v3**:
> tag `gate-s/baseline-v3` (WP-K5 build semantics: analytic vs OCCT), see
> `docs/evidence/gate_s/FREEZE_v3.md` · design:
> `docs/evidence/plan_audit/GATE_S_SPEC.md`, `docs/NEXT_ROUND_PLAN_V3.md` §4.1/§5.2.

Gate-S turns "we fixed 90%" into one measurement. It drives the **shipped
product entry points only** (HTTP `/api/*`, MCP `/api/mcp` JSON-RPC, and the
`aether-app` CLI binary) and classifies every case into four buckets:

```
pass     behaviour is correct against an independent oracle (for must_fail cases:
         a clean explicit refusal with a reason and all auxiliary assertions)
refused  positive case where the product explicitly refused a capability it does
         not have — only S/A/R/D classes count as resolved; M-class refusals are
         reported separately (`refused_m_class`) and never count as resolved
lie      the product answered "success" but returned a wrong / empty / stale artefact,
         or a must_fail case returned 2xx / refused uncleanly
unknown  timeout, crash, absent entry point, M-class capability gap or otherwise
         undecidable (fail-closed)
```

Hard gate: `lie == 0` on S-class cases — **machine-enforced**: `run.py` exits 1
when any S-class LIE exists (the report is still written). Ratios are reported
separately (v2, V3 §5.2-4): `fixed_ratio = pass/total` and
`resolved_ratio = (pass + refused_non_M_class)/total`; the v1 formula is kept as
`resolved_ratio_v1_formula` for comparison only.

D-018 (must_fail PASS accounting): a `must_fail` case whose required behaviour
**is** an explicit refusal gets verdict PASS but is tagged
`pass_required_rejection`; the report counts them (`pass_required_rejection_count`)
and also emits `fixed_ratio_strict = (pass - pass_required_rejection)/total` —
capability actually delivered. `resolved_ratio` is unchanged.

## Build semantics (v3, after WP-K5)

WP-K5 made OCCT the **product default** (`crates/aether-app/Cargo.toml:
[features] default = ["occt"]`), so the two Gate-S builds are:

| build | meaning | build command | binary |
|---|---|---|---|
| `analytic` | pure-Rust parser kernel (the pre-WP-K5 product default) | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app --no-default-features` | `target/analytic/debug/aether-app.exe` |
| `default` | **shipped product default = OCCT** | `cargo build -j 1 -p aether-app` | `target/debug/aether-app.exe` |
| `occt` | legacy alias of `default` (same binary and sha) | same as `default` | `target/debug/aether-app.exe` |
| `both` | cross-build comparison: analytic + default | both of the above | both |

A case's `build` field selects one of these; `both` runs it twice. Every report
records `build_semantics`, `counts_by_build` (lie distribution per build) and
each binary's sha256 + `stable_during_run`. v2's `default` column actually
measured the OCCT kernel (D-032), so only v3 reports are valid analytic-vs-OCCT
comparisons — see `case_change_records/0006-k5-build-semantics.json`.

No solver/kernel API is imported. `python tools/gate_s/run.py --fast` returns a
JSON report with a concrete `lie_count`; `--full` adds exports, STEP/STL
oracles, MCP/CLI probes, performance and both-build comparison.

Each run copies the used binaries into `target/gate_s_bin/run_<timestamp>/` and
re-hashes them after the run (`binaries.sha256_after_run`,
`stable_during_run`): the shared `target/` directory is rebuilt by other work
packages, and a kernel swap landing mid-run must never be mixed into one
report. Use `--tested-source-commit <sha>` to pin the commit the binaries were
built from when `git HEAD` has moved on; the report records both
`tested_source_commit` and `repo_head_at_run`.

Reproducing the **v1 (pre-fix) baseline** with the restored 168-case corpus
(binaries preserved under `target/gate_s_bin/0f8e5cc/`, untracked).  Write the
output to `target/…`, never over `docs/evidence/gate_s/report_baseline.json`:
that file is the preserved v1 artefact (see `FREEZE.md` §6).  The corpus build
labels are v3 semantics (`analytic` = the pre-WP-K5 default binary), so the old
default binary is passed as `--binary-analytic`:

```
python tools/gate_s/run.py --fast \
   --tested-source-commit 0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69 \
   --binary-analytic target/gate_s_bin/0f8e5cc/aether-app-default.exe \
   --binary-occt     target/gate_s_bin/0f8e5cc/aether-app-occt.exe \
   --json target/gate_s_v1_remeasure.json
```

On the restored corpus this returns `lie=81` (v1 file said 78 because three LIE
cases had been deleted; see `case_change_records/0001-…`).

If those copies are lost, rebuild the same commit in a detached worktree:
`cargo build -j 1 -p aether-app --no-default-features` for the analytic binary
and `cargo build -j 1 -p aether-app --features occt` for the OCCT binary, then
pass them via `--binary-analytic/--binary-occt`.

## Layout

| path | purpose |
|---|---|
| `run.py` | runner: `--fast` (<=6 min) / `--full` (<=40 min), both builds, JSON report |
| `driver.py` | owned `aether-app --serve` processes, HTTP/MCP/CLI transport, handle-count probe |
| `model.py` | case schema, 36 atomic assertion types, shipped-byte parsers (STEP/STL/DXF/SVG), verdict classifier |
| `gen_cases.py` | generator for all three corpora (Corpus-A mechanically from `matrix.json`) |
| `cases/a_matrix.json` | Corpus-A: 66 cases = `matrix.json` 66 rows (33 scenarios x 2 builds) |
| `cases/b_delivery.json` | Corpus-B: 28 cases = the 10 grading dimensions A–J of `INDUSTRIAL_CHALLENGE.md` |
| `cases/c_honesty.json` | Corpus-C: 71 cases = 24 silent errors + 3 known S lies + 5 LEAD_PROBES + 39 audit/capability probes (165 cases in total) |
| `coverage.py` | register coverage self-check -> `docs/evidence/gate_s/coverage.json` |
| `proven_red.py` | run one case at an arbitrary commit -> exit code + output summary JSON |
| `cases/` is generated | `python tools/gate_s/gen_cases.py` rewrites the three JSON files |

## Case schema

```json
{
  "id": "A-S6b-default",
  "corpus": "A", "class": "A", "build": "default", "mode": "fast",
  "kind": "sequence",
  "steps": [
    {"op": "evaluate", "model": "docs/evidence/deep_test/models/s06b_manifold_ref.aether"},
    {"op": "export", "kind": "stp"}
  ],
  "expect": {
    "http": 200,
    "error_empty": true,
    "watertight": true,
    "volume_expect": 886642.1113068106,
    "volume_rel_tol": 1e-6,
    "representation": "honest",
    "schema": "AP242"
  },
  "register_ids": ["A04", "A06"],
  "oracle": "matrix.json expected_master (z-slab integration)",
  "title": "..."
}
```

Step ops: `evaluate` (`model` or inline `source`, optional `source_pad`,
`source_from_mcp`), `export` (kind), `mcp` (name/arguments), `http`
(method/path/body), `snapshot` (index), `cli` (args). `repo`-kind cases assert
shipped-ledger facts (docs/CI/assets) and need no server.

`mode` is the minimum budget that runs the case; `build` is `analytic`
(pure parser), `default` (shipped product default = OCCT), `occt` (legacy alias
of `default`) or `both` (analytic + default). A case is `must_fail: true` when
the expectation is a refusal.

### `also_builds` (WP-X1, D-039/D-045)

`build` is the case's **primary** build label. The optional, additive
`also_builds` list makes the same assertion group also execute on extra builds:

```json
{"id": "B-A-housing-volume", "build": "analytic", "also_builds": ["default"], ...}
```

* expansion: `case_builds = expand(build) + expand(also_builds)`, order preserved,
  `both` still expands to `analytic`+`default`;
* **build-family de-duplication**: `occt` is the same shipped binary as `default`
  (WP-K5/D-032), so a label whose family is already present is never run twice;
* `load_cases` fails closed on unknown labels, non-list values, and
  `also_builds` entries that are redundant with the primary build;
* when the field is absent the selection is byte-identical to the v3 mapping —
  the instrument change is backward compatible.

Why it exists: after WP-K5 the product default is the OCCT build, and the v3
mapping put 123 product-capability cases on `analytic` only, so the shipped
build had real execution evidence for only 7/63 open register rows (D-039).
`also_builds` lets a build-agnostic case be measured on both builds without
losing its analytic-side measurement. Self-test:

```
python tools/gate_s/selftest_select.py        # schema/expansion/selection/corpus
```

Corpus changes that use the field are recorded in
`docs/evidence/gate_s/case_change_records/` (WP-X1 batch record).

## Report fields (schema_version 4)

Besides the v3 fields, `run.py` writes:

* `case_corpus_sha` — SHA-256 over the sorted corpus files (bytes), so a report
  pins the corpus it measured;
* `register_coverage` — per-build **executed** register coverage
  (`per_build[family].covered_open`, `covered_open_ids`, `lie`, `s_lie`) plus the
  union over builds; `occt` folds into `default` (same binary);
* `s_lie_count_by_build` / `s_lie_count_by_build_family`,
  `s_lie_count_product_default`, `s_lie_count_analytic`;
* `hard_gate.basis` — per **D-034** the machine gate is the shipped
  product-default build's S-class LIE count (0 required). A run that never
  executed the product default cannot certify that gate; an analytic-only run
  still fails on its own S-class LIE count, and the analytic residual is always
  disclosed (never claimed zero).

## Atomic assertion types (36 executable)

The Gate-S spec lists 13 keys; `volume_rel_tol` is the tolerance parameter of
`volume_expect`, so 12 are standalone checks. WP0.2 required "13 -> 20"; we
implement all 12 + all 12 planned additions + 11 audit helpers, i.e. **35
executable assertion types**:

| # | type | oracle / semantics |
|---|---|---|
| 1 | `http` | status code (int / `2xx` / `4xx` / `5xx`; `{step, value}` selector) |
| 2 | `error_empty` | `/api/evaluate` must not carry `evaluation.error` |
| 3 | `volume_expect` + `volume_rel_tol` | last snapshot volume (or `volume_selector: {step_index, field}`) vs independent oracle |
| 4 | `bbox_tol_mm` | bbox min/max vs closed form |
| 5 | `representation` | STEP `MANIFOLD_SOLID_BREP` / `FACETED_BREP` / `honest` (= MANIFOLD or an explicit `degraded` flag) |
| 6 | `schema` | STEP `FILE_SCHEMA` must contain `AP242` |
| 7 | `export_bytes_gt` | export payload size |
| 8 | `roundtrip_rel_tol` | reported volume vs divergence integral of the shipped STL (STEP re-import becomes the oracle once M04 exists) |
| 9 | `shell_count_equals_solids` | `CLOSED_SHELL` count (one per disjoint solid) |
| 10 | `no_stale_state` | a failed evaluate must return zero snapshots |
| 11 | `status_on_failure` | failure must be a non-2xx with a reason (S04/WP-S1) |
| 12 | `elapsed_lt_s` | wall-clock budget |
| 13 | `degraded` | lossy/simplified results must carry `degraded:true` (+reason) |
| 14 | `error_text` | error message must be non-empty / contain a cause |
| 15 | `angle` | draft angle measured from the shipped STL geometry (`draft_deg`) |
| 16 | `edge_count` | snapshot edge/face census or convex-edge census |
| 17 | `mass` | mass/density product export |
| 18 | `inertia` | inertia tensor product export |
| 19 | `bom_rows` | BOM product export |
| 20 | `interference_volume` | injected-overlap model final volume vs analytic |
| 21 | `min_distance` | solid-to-solid minimum distance product entry |
| 22 | `drawing_dim_count` | 2D delivery DXF entity census (`DIMENSION` or chosen field) |
| 23 | `handle_count` | OS handle count of the server process around repeated OCCT rebuilds |
| 24 | `channel_available` | export/MCP channel must be non-empty **or** fail loudly with a reason (never `200 + 0 bytes`) |
| 25 | `watertight` | snapshot `is_watertight` |
| 26 | `violation_count` | DFM/DRC verdict census |
| 27 | `audit_issue_count` | geometry-health verdict census |
| 28 | `face_id_stable` | TNP: face ids survive a parameter change |
| 29 | `step_contains` | required STEP entities / substrings |
| 30 | `mcp_supported` | MCP `supported` flag, and refusals must carry a reason |
| 31 | `repo_check` | D-class ledger/doc facts (`exists`/`contains`/`not_contains`/`test_ledger`) |
| 32 | `volume_upper_bound` | one-sided oracle (a subtractive feature must not add material) |
| 33 | `volume_lower_bound` | one-sided oracle |
| 34 | `cli_ok` | CLI exit code + stdout marker |
| 35 | `empty_result_not_exportable` | an evaluation that yields an empty solid must not export a file |

## Verdict rules (the exact classifier, v2)

* **pass** – every assertion in `expect` holds.  For a `must_fail` case this
  requires a clean 4xx refusal carrying a machine-readable reason **and** every
  auxiliary assertion (`no_stale_state`, `error_text`, `status_on_failure`,
  `error_empty`, …) to hold.  Such a PASS is tagged `pass_required_rejection`
  (D-018) and excluded from `fixed_ratio_strict`.
* **refused** – positive case (expects a capability) where at least one
  assertion fails **and** the product explicitly refused with a machine-readable
  reason; for S/A/R/D classes only.  Accepted: HTTP 4xx carrying `error_text` or
  a JSON `error`/`reason` message, or MCP `supported:false` + `reason`/`hint`.
  A 5xx (server failure) or an unstructured body is **not** an explicit refusal.
  M-class (capability-missing) refusals are reported in `refused_m_class` and
  classified UNKNOWN so that `resolved_ratio` is not inflated (V3 §5.2-4).
* **lie** – positive case where the product returned a 2xx "success" and an
  expectation failed (wrong value, empty payload, stale snapshot, missing
  degraded flag), or a `must_fail` case that returned 2xx, or a `must_fail` case
  whose 4xx refusal was unclean (e.g. old snapshots still served, missing reason,
  wrong status class).
* **unknown** – timeout/crash, a capability with no product entry point at all
  (fail-closed), a missing oracle for a weak assertion (inertia/min_distance),
  an M-class capability refusal, or a `repo`/asset check whose absence cannot be
  attributed to a success claim (`absent_is_unknown`, honoured only when every
  failed assertion is itself absent or a `repo_check`).

Unknown/misspelt keys in `expect` fail closed as UNKNOWN, and `load_cases`
rejects a corpus with unknown expectation keys, cases without an executable
assertion, or duplicate ids.

## Budgets

* `--fast`: **157 results** (153 fast-mode cases; the 4 `both` cases run on
  analytic + default), v3 measured **101.5 s** on `tested_source_commit=7da123e`
  (budget 360 s). Slow scale cases (`S16b/c/d/g/h`, housing/asm models, CLI
  builder, 48-hole performance) are `mode:"full"` and are reported as not run.
* `--full`: **184 results** (180 cases + the 4 `both` extra builds), v3 measured
  **533.2 s** (budget 2400 s). The report records `elapsed_secs` and
  `budget_ok` from the run.
* Historical: v2 (`tested_source_commit=78b17e3`) measured 127.6 s / 780.0 s for
  141 / 168 results; its `default` column actually ran the OCCT kernel (D-032),
  so only v3 is a valid analytic-vs-OCCT comparison.

## Freeze v3

`tools/gate_s/**` is frozen by tag `gate-s/baseline-v3`; the tag points to a
freeze commit that is **not on master** (Lead owns the master commit). See
`docs/evidence/gate_s/FREEZE_v3.md` for the build semantics (analytic vs
default/OCCT), frozen scope, case/assertion/tolerance tables and the v2→v3
change list; any later case/tolerance/build change requires a
`case_change_records/` entry (GATE_S_SPEC §4.1, V3 §5.2-2). The v2 freeze is
preserved in `FREEZE.md` (historical).

## Register coverage

`coverage.py` (also invoked by `run.py`) writes
`docs/evidence/gate_s/coverage.json`. Denominator rule (written into the JSON):

* `register.json` has 72 rows = **63 `open`** + 9 `fixed_in_15A`;
* M1 coverage denominator = the 63 open rows; every open row must be referenced
  by `>= 1` case's `register_ids`;
* the 9 fixed rows are excluded from the denominator and listed separately;
* uncovered rows (if any) are listed with a reason, never hidden.

## proven-red

```
python tools/gate_s/proven_red.py --commit 0f8e5cc --case S1-export-igs-empty
```

Runs the case against a product binary built **from that commit** (a detached
`git worktree` + cold `cargo build -j 1` when the commit is not the clean
current HEAD), then writes `docs/evidence/gate_s/proven_red_<case>.json` with
the binary sha256, observed steps, failed assertions and a one-line
`output_summary`. Exit codes: `0` green (not proven-red), `1` red (proven-red
recorded), `2` collector failure. The collector never edits source, never
commits and never touches the main worktree.

## Known limitations (honest)

* **STEP re-import is UNKNOWN**: no import product entry exists (M04), so
  `roundtrip_rel_tol` uses the shipped ASCII STL as the second geometry channel
  until WP-D5 lands. Cases that specifically demand STEP re-import are recorded
  as absent/UNKNOWN rather than passed.
* **`handle_count`** measures the OS handle count of the server process; it can
  capture OS-level leaks but not Rust-side object leaks inside the OCCT bridge.
* **`repo_check`** cases assert shipped facts (test ledger line count, README
  claims, CI/assets) – they cannot prove runtime behaviour on another OS.
* Fast mode skips `mode:"full"` cases (scale/CLI/housing/asm). The report lists
  exactly which cases ran.
* The instrument is frozen against `0f8e5cc`; changing an assertion or tolerance
  requires a `case_change_record` (GATE_S_SPEC §4) and a new baseline.
