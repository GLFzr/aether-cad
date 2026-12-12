# Changelog

## Unreleased

### Phase 0: Engineering Hygiene & Portability
- Added `.gitignore` (excluding `target/`, `exports/`, `apps/workbench-ui/node_modules/`, `apps/workbench-ui/dist/`).
- Added `LICENSE` (MIT), `README.md`, `CHANGELOG.md`, `rust-toolchain.toml` (`1.99.0`), `rustfmt.toml`, `clippy.toml`, and `.github/workflows/ci.yml`.
- Updated all 9 crate `Cargo.toml` manifests to inherit `license`, `authors`, and `repository` from `[workspace.package]` with per-crate `description`.
- Replaced hardcoded `g:/newcad` / `g:\newcad` paths in integration tests (`capability_boundary_eval.rs`, `chassis_boundary_eval.rs`) with `std::env::temp_dir()`, and in Python CATIA COM scripts (`scripts/catia_import_*.py`) with CLI arg / relative repo root resolution.
- Eliminated all workspace clippy warnings (`cargo clippy --workspace --all-targets -- -D warnings` passes with 0 warnings).

### Phase 1: Verification Hardening & Silent Bug Fixes
- **Watertightness & Mass Properties**:
  - `exact_brep.rs`: Strengthened `validate_closed_manifold` to verify non-empty topology, `outer_shell` face references, dangling edges, and vertex-to-curve endpoint tolerances.
  - `exact_tessellator.rs`: Computed `is_watertight` via `validate_closed_manifold()` and positive signed volume instead of trusting `outer_shell.is_closed`; added 2D bridge visibility intersection check in `merge_outer_and_holes_2d`.
  - `brep.rs`: Added `validate_triangle_mesh_manifold` checking boundary edges (`adj == 1`), non-manifold edges (`adj > 2`), and misoriented triangle half-edges (`(a->b)` vs `(b->a)`); removed `.abs()` in `compute_mass_properties` so inverted meshes are exposed rather than masked; fixed `BooleanUnion` to build `bsp_a_full` from full `a_polys`.
  - `tessellator.rs`: Switched `HybridGeometryKernel::boolean_op` to use `tessellate_exact_brep_to_solid(&exact_res)` as primary solid when `exact_solid.is_watertight && exact_solid.volume_mm3 > 1e-6`, falling back to BSP only when exact fails.
- **Inverted Winding & Geometry Bug Fixes**:
  - `exact_features.rs`: Fixed inverted cross-section winding in `build_skinned_solid_from_sections` (fixed negative signed volume on `Rear_LED_Lightbar`, `sweep_elbow`, `loft_4_4`, `loft_4to8`) and fixed side-quad vs cap winding mismatch in `revolve_profile_brep` (`rev120` 8 misoriented edges).
  - `exact_boolean.rs` & `brep.rs`: Documented the right-handed local frame `(x, y = z × x, z = plane_normal)` in `extrude_polygon_exact` / `extrude_polygon_brep`.
  - `chassis.rs`: Fixed `CHS-SIL-02` rocker sill contour coordinates (`y_2d in [-118, 0]`) so it extrudes `Z in [125, 243]` and receives all 6 lightening bores (`Z=184, R=24`), with explicit Z-bbox and >= 6 cylindrical face assertions.
  - `chassis.rs`, `porsche911.rs`, `turbofan_engine.rs`: Wired `ERR_NO_OP_BOOLEAN` (`|dV| < 1e-3`) and `ERR_CATASTROPHIC_OVERCUT` (`> 95%`) checks into `k_bool` / `k_boolean`.
- **Probe & HTTP Server Hardening**:
  - `capability_boundary_eval.rs` & `chassis_boundary_eval.rs`: Replaced hardcoded `"PASS"` and silent `"WARN"` checks with real `assert!` conditions and accurate `boundary_note` descriptions (`T1.5_24` truthfully reports `KNOWN_BSP_LIMIT`).
  - `server.rs`: Implemented full header + `Content-Length` loop reading (`read_http_request`), strict JSON validation returning `400 Bad Request` on invalid payloads, and restricted CORS `Access-Control-Allow-Origin` to localhost / `127.0.0.1` origins, with unit tests covering fragmented >80 KB payloads and origin checks.

### Phase 2: Exact PCurve Systemization & Analytic Volume
- **PCurve (dual-domain) system**:
  - `exact_brep.rs`: `ExactSurface3D::project_point_to_uv` — closed-form inversion for plane/cylinder/cone/sphere/torus, damped Gauss-Newton for B-spline surfaces.
  - `exact_brep.rs`: `interpolate_cubic_bspline_2d` + `synthesize_pcurve_for_edge` + `populate_missing_pcurves` — every CoEdge now carries an explicit `pcurve_uv` fitted to `(u(t), v(t))`.
  - `exact_brep.rs`: `validate_three_curve_consistency` / `validate_strict_three_curve_consistency` enforce `‖C_3D(t) − S(u(t),v(t))‖ ≤ tol` over sampled parameters. CoEdges without a PCurve are projected and verified, never silently skipped.
- **Root-cause fix in thickened Class-A sheets**:
  - `class_a_surf.rs`: `exact_thicken_sheet_to_solid` previously parameterized the top boundary, bottom boundary and ruled side surface with three *different* chord-length vectors, so the affine side-wall PCurves `(t,0)/(t,1)/(0,v)/(1,v)` were inconsistent. A single shared `u_params` vector is now used for both 3D boundary curves and the ruled surface, making the affine maps exact (worst side-wall three-curve error **2.85 mm → 3.6e-13 mm**).
  - Regression guard `test_thickened_sheet_ruled_side_wall_pcurves_are_parameter_consistent` in `brep_ssi_suite.rs` (fails at 2.85 mm if reverted).
- **Analytic volume**:
  - Exact Pappus / Gauss-Legendre and 7-point Dunavant quadrature replace triangle chord approximations for revolved and curved-face solids, removing the systematic 40-segment polygonal bias (analytic-annulus and CATIA STEP references now agree within 0.1 %: `11_HPC` 2,817,403.50 vs 2,817,238.60 mm³ = 0.006 %, `05_OGV` 0.016 %, seat 0.002 %).
- **Mesh/BSP robustness**:
  - `brep.rs`: tolerance-based vertex welding (`1e-7` mm spatial hashing with 27-cell neighborhood), directed-edge duplicate/spur collapse, T-junction healing, and ear-clip 3D polygon triangulation with positively oriented fans.
- **Verification**: new `test_knuckle_carrier_union_and_shutline_split_are_watertight` and `test_exact_kernel_and_step_volume_consistency` (7 sub-checks incl. CATIA STEP reference volumes).

### Phase 3: MCP Tool Honesty (no fabricated results)
- Removed `default_fallback_snapshot()` and all 8 silent `DeterministicMockKernel` fallbacks from production tool paths.
- Every tool result now carries an explicit envelope: `tool`, `supported`, `status`, `source` (`kernel` / `workspace` / `catalog` / `mock`), plus `degraded: true` + `reason` for the one remaining opt-in mock path.
- Implemented for real: `aether_render_section_cut` (triangle/plane slice → contours, area, perimeter, hatched SVG), `aether_evaluate_surface_continuity` (G0/G1/G2 on analytical faces and NURBS patch seams), `aether_fit_nurbs_from_point_cloud` (Piegl–Tiller A9.6 least squares + surface interpolation with measured residual), `aether_search_standard_parts` (provenanced ISO 4762 / 4032 / 7089 / 15 table), `aether_check_dfm_manufacturability`, `aether_run_fast_fea_static` (Hex8 PCG on a declared bbox-cantilever idealisation).
- Explicit `supported: false` + reason + hint for `aether_get_spatial_anchors` (no in-process producer).
- `aether_git_*`, `aether_decompile_step_to_dsl`, mechanism simulation and manufacturing-bundle tools no longer fabricate: they require a real evaluated snapshot and report missing inputs.
- New modules: `honesty.rs` (result envelope), `section.rs` (plane slicer), `surfaces.rs` (continuity/curvature/LSQ fitting), `catalog.rs` (standard parts).
- Tests: 27 in-crate tests including a structure-validating 24-tool dispatch test, an unsupported-honesty sweep, and a mock-provenance sweep.

### Phase 4: Assembly Solver, Real Interference, Geometry-driven FEA/DFM
- **Mate solver (`mates.rs`)**: reworked as explicit Gauss–Seidel `mate_pass(apply)` iterations.
  - Convergence is honest: `converged = iterations > 0 && max_residual <= tol`; `solve_mates(0, tol)` now reports `converged: false` with a `reason` instead of pseudo-converging on a zero residual.
  - Three new mate types: `CoincidentPlanes`, `DistancePoints`, `AngleBetweenPlanes`.
  - DOF accounting and over-constraint detection: `MateSolveReport` now exposes `dof_remaining`, `over_constrained`, `per_mate_residuals`, `unsolved_parts`, `reason`.
  - Grounded parts never move; a single free part absorbs the full correction; two free parts split 50/50; mate order is deterministic (repeat solves are bit-identical).
  - Clash detection gained **containment** (ray-parity point-in-mesh, catches a part swallowed by another) and coplanar face-overlap for touching axis-aligned boxes.
- **Kinematics (`kinematics.rs`)**: the crank-slider sweep built the slider AABB in crank-local coordinates and ignored the body `world_origin` and prismatic axis, making interference with world obstacles geometrically impossible. The slider is now placed at `world_origin + axis · offset`; `min_clearance_mm` is reported over the sweep.
- **FEA (`fea_lite.rs`)**: new `voxelize_triangles` (ray-parity occupancy from real triangles, uniform voxels, dims scale linearly with part size) and `FastVoxelFeaSolver::solve_voxel_static` (26-neighbour spring lattice, Jacobi-preconditioned CG on the actual occupied voxels).
- **DFM (`dfm.rs`)**: CNC bore depth is measured along the cylinder's real axis (`cylinder_axis_index`) instead of bbox Z; new `DFM-CNC-004` thin-wall / break-out check from true opposite-face distance.
- Tests: 28 in-crate tests (was 7); every new test fails on the old behaviour it guards (zero-iteration convergence, X-axis deep bore, world-origin-ignoring sweep, containment without piercing).

### Phase 5/6/8: AP242 PCURVE/FACETED STEP I/O, HLR Slicing, Multi-Body App Wiring & CATIA Gate
- **STEP AP242 Export (`step_io.rs`)**:
  - Added 2D parameter-space entity emitters (`CARTESIAN_POINT`, `DIRECTION`, `LINE`, `CIRCLE`, `ELLIPSE`, rational/non-rational `B_SPLINE_CURVE_WITH_KNOTS`), `PCURVE`, `DEFINITIONAL_REPRESENTATION`, `SURFACE_CURVE`, and periodic `SEAM_CURVE` on `EDGE_CURVE`s.
  - Solids without `exact_brep` now honestly export `FACETED_BREP` + `FACETED_BREP_SHAPE_REPRESENTATION` + `POLY_LOOP` instead of mislabeling polyhedra as `MANIFOLD_SOLID_BREP`. Across the 82 regenerated standalone parts, 57 emit `MANIFOLD_SOLID_BREP` (with 7,352 `PCURVE`s, 3,437 `SURFACE_CURVE`s, 239 `SEAM_CURVE`s) and 25 emit `FACETED_BREP`.
- **STEP AP242 Parser (`step_parser.rs` + `step_ap242_roundtrip.rs`)**:
  - Added quote-aware `/* ... */` comment stripping, `FACETED_BREP` / `FACE_SURFACE` / `POLY_LOOP` reconstruction, ISO 10303-42 `$` omitted Z/X placement defaults, partial arc `[t_start, t_end]` parameterization, and `SURFACE_CURVE` / `SEAM_CURVE` / `PCURVE` extraction (`5/5` AP242 & FACETED roundtrip tests pass).
- **HLR Section Slicing (`hlr_drafting.rs`)**:
  - Replaced the bounding-box placeholder rectangle in `AnalyticalHlrEngine::export_section_cut_svg` with true triangle-mesh plane intersection loops (`fill-rule="evenodd"`, `url(#ansi31)`) and open-segment fallback.
- **CATIA COM Verification Scripts (`scripts/catia_audit_common.py`, `scripts/catia_import_*.py`)**:
  - Added shared STEP representation auditing and enforced hard non-zero exit gates on import failures or volume deviations (`<= 0.5%` analytical, `<= 1.0%` freeform/faceted).
- **App Parameterization & Multi-Body Mates (`crates/aether-app`)**:
  - Threaded `ChassisSpec`, `PorscheSpec`, and `TurbofanSpec` into geometry, placements, and manifests; added `pose_export.rs` (`step_instances_from_solved_poses`, `PoseExportAudit`).
  - Wired multi-body ungrounded mate chains across all three assemblies (8 wheel-end parts across 4 2-level corner chains in `chassis.rs`; 4 rims + `Tire_FL_20in` in `porsche911.rs`; 3 bearing races + fan hub + nose spinner 2-level chain in `turbofan_engine.rs`).
  - Upgraded front jounce clearance to traverse real obstacle Z bands (`Front_Damper_Body_LH` binding at `15.82 mm`) and fan tip clearance to sweep 72 azimuths with centrifugal growth + ovality + 36-step 3D rotated blade vertex verification (`verify_fan_blade_vs_cowl_3d_overlap`).
- **Workbench UI (`apps/workbench-ui`)**:
  - Added `postcss.config.js`, `src/providers/backendClient.ts`, explicit `VITE_USE_MOCK=1` opt-in gating with UI mock badge, and real Vitest (`45/45`) + Vite production build (`tsc --noEmit && vite build`).

---

## [0.1.0] - 2026-12-12

> 上面的 Phase 0–8 段落是**历史工作日志**（按时间累积，写法不统一，保留原样不改）。
> 从本版本起，本文件按 Keep a Changelog 的形态记录；对外发布说明见
> [`docs/RELEASE_NOTES_v0.1.0.md`](./docs/RELEASE_NOTES_v0.1.0.md)，能力边界见
> [`docs/CAPABILITY_SCOPE.md`](./docs/CAPABILITY_SCOPE.md)。

首个对外版本。定位：**参数化单件建模 ＋ 装配入口子集 ＋ 可自校验多格式交付**的 CAD 内核与 AI 原生工作台；
**不是**大装配 / Class-A 自由曲面 / 接触类 FEA 工具。

### Added

- **确定性 CLI（W10）**：`aether-app <command>` 22 条命令。每条命令在进程内直接调用
  `LiveAppBackend::dispatch_http`，不占端口、不依赖浏览器与 Node；stdout 恰好一个 JSON 信封，
  退出码 `0/2/3/4/5` 是稳定 API；`script <file.json>` 在单进程内共享同一个内核工作区。
- **MCP 产品通道补齐**：`aether_rollback_to_feature`（真截断构造时间线）与
  `aether_check_interference`（多体干涉窄相）成为真工具，MCP 工具面扩到 30 个；
  `docs/cli_parity.json` 由 12 提到 14 covered / 39 n_a / 37 deferred。
- **FSEC 128S1P 电池箱交付样例（R1 → R4.2）**：L0–L4 五级门禁全 PASS。
  `audit --strict` 退出码 0、`P0=0 / P1=0 / P2=0`；861 实例 / 63 master / `exact 63/63`（faceted 0）；
  统一 STEP 5,589,215 B；BOM 71.204 kg vs 几何 71.341 kg；五维物理核验（防悬空 / 电路拓扑 /
  流道密封 / 电气间隙 / 包络）全部 `passed`。
- **L4 派生审图物**：把 CATIA 的交互式 Hide/Section 变成几何派生产物——无盖总装 1 个 ＋ 剖切件 3 个
  ＋ 80 mm 放大试样 3 个，全部为 Part 21 且无 `FACETED_BREP`，剖切面与 2D 剖面 SVG 同平面；
  26 张 3064×1804 实机截图逐张读图（`docs/evidence/fsec_battery_verify_20261209/L4_REVIEW.md`）。
- **文档门禁**：`tools/docs_gate/`（AUTO 数字块生成 + 校验 + 块外漂移数字扫描），
  使"测试数/Gate-S 数字"只能有一个来源。
- **仓库门面**：`README.md` 重写、`CONTRIBUTING.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md`、
  issue/PR 模板、`docs/ASSETS.md`、`docs/GITHUB_ABOUT.md`、本版本段。

### Changed

- **STEP `FILE_NAME` 时间戳**由写死字面量改为真实导出时刻（`AETHER_STEP_TIMESTAMP` 可钉住字节），
  审计 `P2` 从 71 归零；代价是 STEP 字节不再逐次可复现——这是**故意**的，回归基线只锁结构与计数。
- **产品默认构建**走 OCCT（`aether-app` 默认 features 含 `occt`）；纯解析内核降为库路径，
  Gate-S 硬门改以产品默认构建的 S 类 lie 结算（解析残余逐条披露，不再用"产品 0"掩盖）。
- `export dxf` 的语义写清：它走钣金展开通道，对无钣金属性的实体**恒不可用**（HTTP 501 → CLI exit 4，不落文件）。

### Known limitations（当前没有，不是"计划中"）

- **Gate-S 全量仍有 34 条 lie**：产品默认 15 条非 S ＋ 解析路径 19 条，已披露并映射到 open register；
  解析路径另有 2 条 S 类残余（圆角折面近似）。`fixed_ratio 0.749`——约四分之一被审行为没真修。
- **性能**：圆盘多孔族仍超目标（失败用例保留在 WP-K11 报告）。
- **产品接线缺口**：R02/R03 请求级预算端到端、M16 装配/机构产品入口、M17 OCCT-owned 句柄六只读通道、
  S09 部分可行圆角产品级 warning。
- **交付形态**：单 exe ＋ `.bat` 启动器；没有安装器、没有代码签名、没有自动更新、没有崩溃上报；
  端口 7878 硬编码在 UI bundle 内。
- **平台**：只有 Windows 产品包；Linux 仅验证构建与测试（WSL 记录）。
- **CI**：仓库无 remote，`.github/workflows/ci.yml` **从未在 GitHub 上执行过**，状态 UNVERIFIED。

### Verification（2026-12-12，Windows）

| 项 | 命令 | 结果 |
|---|---|---|
| 测试 | `RUST_TEST_THREADS=1 cargo test --workspace` | 926 passed / 0 failed（单线程口径；单一数据源 `docs/evidence/docs_gate/test_counts.json`） |
| 格式 | `cargo fmt --all -- --check` | 无输出、exit 0 |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | 0 warning |
| 交付审计 | `audit_spec_cad.py --strict` | exit 0，`P0=P1=P2=0` |
| 文档数字 | `python tools/docs_gate/check.py` | PASS |
| CLI 冒烟 | `aether-app health` / `eval` / `export stp` | JSON 信封正确、退出码符合契约 |

