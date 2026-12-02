# T0 baseline — environment and test evidence

Captured 2026-12-02 (Asia/Shanghai) on the execution host, before any Phase 9–14 change.
Reproduce with `scripts/env_selfcheck.sh --with-tests --evidence docs/evidence/T0.2_env_selfcheck.log`.

## Baseline commit

| | |
|---|---|
| Branch | `master` |
| HEAD at start | `4e70f56` (docs: add execution-ready Phase 9-14 plan…) |
| HEAD after T0.1/T0.2/T9.2 | `14b9a6b`, `f3f8815` |
| Work tree | clean |

## Toolchain

| Tool | Version / path |
|---|---|
| cargo | 1.99.0 (5f94df478 2026-08-27) |
| rustc | 1.99.0 (b940084d7 2026-09-28) |
| Node | v24.21.0 (`~/.dsh/.../dependencies/node/bin/node.exe`) |
| pnpm | 11.28.5 |
| Python (scripts) | DSH bundled 3.x (no win32com) |
| Python (CATIA) | `G:\tools\catia-v5-mcp-server\.venv\Scripts\python.exe` = 3.12.10 |
| CPUs | 28 |
| Disk free (G:) | 854 GiB |

## Test baseline (`docs/evidence/T0_baseline_tests.log`)

`cargo test --workspace --no-fail-fast` → **118 passed / 0 failed**, wall ≈ 4–5 min.

Per-suite timings (debug profile):

| Suite | Tests | Time |
|---|---|---|
| `aether-app` unit | 5 | 0.01 s |
| `capability_boundary_eval` | 1 | 24.39 s |
| **`chassis_boundary_eval`** | 1 | **188.16 s** ← T9.3 target |
| `golden_cad_benchmarks` | 11 | 10.47 s |
| `industrial_stp_export_verification` | 2 | 0.00 s |
| `phase6_app_wiring_eval` | 8 | 2.68 s |
| `aether-assembly` unit | 28 | 0.84 s |
| `aether-decompiler` unit | 1 | 0.00 s |
| `aether-kernel` unit | 3 | 9.10 s |
| `brep_ssi_suite` | 13 | 10.52 s |
| `step_ap242_roundtrip` | 5 | 0.43 s |
| `aether-lang` unit | 5 | 14.30 s |
| `aether-math` unit | 5 | 0.04 s |
| `aether-mcp` unit | 27 | 0.52 s |
| `aether-render` unit | 3 | 0.07 s |

Static checks: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean.

Frontend: `vitest run` → **45 passed** (43 in `workbench.test.ts`, 2 in `App.test.tsx`) in 3.40 s;
`tsc --noEmit` clean.

Python helpers: `py_compile scripts/*.py` OK for 4 files; new `scripts/tests` suite 7/7.

## Known-red gates at T0 (honest starting state)

| Gate | State at T0 | Owner |
|---|---|---|
| `grep MOCK_ dist/` | **fails** — production bundle emits `MOCK_` strings (738 kB single chunk) | T11.2 |
| `18_Rear_Upright_LH` watertightness | **fails** — 3 open edges logged as `Watertight warning` | T9.1 |
| `chassis_boundary_eval` runtime | 188 s (target ≤ 90 s) | T9.3 |
| CATIA volume baselines | not yet captured | T10.1/T10.2 |
| `FACETED_BREP` count | 25 / 82 | T13b/T13c |

These are recorded here so no later task can claim they were "always green".

## CATIA state at T0

- 31 `CNEXT.exe` processes running (V5-6R2022 SP6); `Dispatch('CATIA.Application')` returns
  `SystemService.Name = CATIASystemService1`, `Documents.Count = 0`.
- Hard rules carried from `G:\catia\AGENTS.md`: never `Quit()` a running CATIA; only the venv
  Python has `win32com`; one client per model at a time; `SaveAs` needs backslashes.
