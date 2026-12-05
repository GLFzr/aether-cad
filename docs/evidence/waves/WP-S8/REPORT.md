# WP-S8 报告 — 交付一致性门（A06 / A07 / A08）

- 分支：`task/WP-S8`（worktree `G:/newcad/.worktrees/WP-S8`）
- 代码/测试提交：`ef46b17`（父 `92af7b5`，WP-S8 分支点）
- 基线（proven-red 用）：`fe48a35`（= 合并前 master；worktree `G:/newcad/.worktrees/WP-S8-red`，产品代码未改，只拷入测试/探针）
- 合并：`4749eb4`（merge master `fe48a35`）+ `178d099`（收尾 merge master `e306129`：WP-K4/WP-I10/WP-S12 lint）。master 已含 WP0.3/WP-S2/WP-S3/WP-S5/WP-S6/WP-S7/WP-S10/WP-S12/WP-I5/WP-K4/WP-I10 等。
- 证据目录：`docs/evidence/waves/WP-S8/`（proven_red.json、baseline 探针与日志、green 日志）
- 报数（V3 §1 口径）：**`fixed = 3`**（A06/A07/A08 的能力与诚实通道都真做出：交付网格 = 精确 B-Rep 的可配置弦高三角化、体积/容差随结果报告、STEP 写读往返修复）；**`resolved = 3`**（无"以拒绝代修复"项）；**`not_covered = 0`**（A06/A07/A08 全部覆盖；产品出口字段与 Gate-S 黑盒用例的缺口见 §5，不计入 not_covered 的能力缺失，属契约/仪器集成项）

## 1. 做了什么（逐条对应 §4.2 WP-S8 的动作）

| # | 动作 | 落地 |
|---|---|---|
| 1 | **三通道体积一致（A06/A08）** | ①`exact_tessellator::tessellate_exact_brep_with_facet_tolerance(exact, FacetTolerance)`：从**同一份精确 B-Rep** 生成交付网格，并返回 `FacetToleranceReport`（请求/实际弦高容差、**实测**最大弦偏差、三角数、网格散度积分体积、解析体积、相对体积误差、曲面面数）。②`HybridGeometryKernel::delivery_tessellation`：snapshot 的 `main_solid_mesh` 与 `solid_mesh`（STL/3MF 出口）都改走该通道（有 `exact_brep` 时），因此**报告的体积与交付的 STL 描述同一个几何**。③实测：loft 叶片在 1e-5 mm 弦高下 `reported = 116,544.000000`、`STL 散度积分 = 116,544.023930`、`STEP 重解析 = 116,544.000000`，三条通道最大相对误差 **2.056e-7**（判据 1e-6）。 |
| 2 | **STEP 写读往返修复（A08）** | 根因定位：`step_parser::parse_edge_curve` 把圆弧参数**归一化到 `[0, 2π)`**（`a_s += TAU`），而 writer 的 PCURVE 参数域就是原曲线的自然分支。于是解析出的 `t` 与原 PCURVE 域相差整圈，`BSplineCurve2D::evaluate` 在域外**钳制为常数**，被平面裁剪的圆柱面内环塌成 4 条直线弦 → 重解析体积 +0.28%（审计同缺陷 +1.61%）。修复：保留 `atan2` 自然分支 `(-π, π]`；闭合边（起点=终点）用顶点角作 seam 参数并扫一整圈。修复后同一夹具：`373,544.301844 → 373,544.301983`（**3.73e-10**），重解析 B-Rep 为闭合流形、面数不变。 |
| 3 | **弦高容差可配置 + 有默认值 + 报告实际值（A07）** | ①`FacetTolerance { chord_tol_mm }`，`Default = 0.05 mm`（沿用文档化 `EXACT_TESSELLATION_CHORD_TOL_MM`）；`HybridGeometryKernel::{facet_tolerance, set_facet_tolerance, facet_tolerance_report}`；非法值（0/负/NaN/∞）拒绝而非夹取。②固定 40 弦 → **按弧长/半径/容差**求段数（`arc_segments_for_tolerance`，含 40 段历史下限、16,384 上限）；B-spline 面 → 按曲率（弦中点偏差探测）求网格维数，直线方向最少 2 段。③实测：R500 孔默认容差下最大弦偏差 **0.049616 mm ≤ 0.05**（基线固定 40 弦为 **1.541333 mm**），三角数 156→888；收紧到 1e-4 mm 时实测 **1.0e-4 mm**、三角数 3076、体积相对误差 4.107e-3→1.110e-5。 |
| 4 | **面 surface_kind 与几何一致（A06/A07 支撑）** | 新增验收断言 `face_surface_kinds_match_geometry`：对 POCKET 夹具逐面核验——11 个 `Plane` 面（全部三角形顶点共面且网格法向与解析平面法向平行）、1 个 `Cylinder` 面（全部顶点到轴线垂距 = 半径，`cylinder_radius_mm` 与解析半径一致），且 `FaceMetadataContract.surface_kind` 与几何种类一致。 |
| 5 | **Gate-S 用例草案 + case_change_record** | `docs/evidence/waves/WP-S8/gate_s_case_draft.json`（A06 收紧版用例、A07 容差上报用例、A08 往返用例，含建议的新断言类型 `facet_tolerance_reported` / `roundtrip_rel_tol_within_reported_tolerance`）+ `docs/evidence/gate_s/case_change_records/WP-S8.json`。**未改 `tools/gate_s/**`**（红线）。 |

## 2. 完成判据自检（命令 + 实测值）

| 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|
| `volume_triangulates_consistently` 绿 | PASSED；loft 叶片配置 1e-5 mm：reported=116,544.000000，STL 散度=116,544.023930，STEP 重解析=116,544.000000；最大相对误差 **2.056e-7** ≤ 1e-6；报告三角数=22,780 与交付网格一致 | `cargo test -j 1 -p aether-kernel --test wp_s8_delivery_consistency` | **通过** |
| `step_roundtrip_rel_error_below_1e6` 绿 | PASSED；盒−孔−型腔（型腔切进孔壁）：in-memory 373,544.301844 → 重解析 373,544.301983，相对 **3.728e-10**；`validate_closed_manifold = Ok`，面数不变 | 同上 | **通过** |
| `facet_tolerance_is_reported` 绿 | PASSED；默认 0.05 mm；R500 实测 0.049616 ≤ 0.05（基线 1.541333）、三角数 888；收紧 1e-4 后实测 1.0e-4、三角数 3076、体积相对误差 4.107e-3→1.110e-5；报告字段含 requested/applied/measured/三角形数/两路体积/相对误差；0/负/NaN/∞ 均 `Err` | 同上 | **通过** |
| `face_surface_kinds_match_geometry`（动作 2 的加验） | PASSED；11 平面 + 1 圆柱逐面核验通过 | 同上 | **通过** |
| 三条都有 proven-red（基线 master 红） | 有；见 §3。A08 = **运行期红**（`2.829845e-3`，exit 101，FAILED）；A06/A07 = **编译期红**（`FacetTolerance`/`FacetToleranceReport`/`set_facet_tolerance`/`facet_tolerance_report` 全部不存在，11 errors，exit 101）+ 基线可编译探针量化缺陷数值 | 见 §3 | **通过** |
| `cargo test -j 1 -p aether-kernel -p aether-kernel-occt --features occt` | 合并树 `-p aether-kernel` **84 passed / 0 failed**（22 个 test 二进制）；`-p aether-kernel --features occt` **110 passed / 0 failed**（22 个 test 二进制）；`cargo fmt --all -- --check` exit 0；`cargo clippy -p aether-kernel --all-targets -- -D warnings` exit 0 | `bash /tmp/final_checks.sh`（合并树 `178d099` = master `e306129`） | **通过** |
| 既有测试一个不少 | 未删除 / 未 skip / 未 ignore / 未放宽任何既有断言。**基线 fe48a35**（未修）`-p aether-kernel` = **80 passed / 0 failed**（21 个二进制，`baseline_kernel_suite.txt`）；**合并树** = **84 passed / 0 failed**（22 个二进制，`green_merged_kernel_suite.txt`）→ 恰好 +4 条本包新增，其余一一对应 | 同左 | **通过** |

日志：`green_merged_kernel_suite.txt`、`green_merged_kernel_occt_suite.txt`、`green_merged_fmt_check.txt`、`green_merged_clippy_kernel.txt`、`green_wp_s8_acceptance_tests.txt`；基线对照 `baseline_kernel_suite.txt`（fe48a35：80 passed / 0 failed）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

基线 `fe48a35`（`G:/newcad/.worktrees/WP-S8-red`，产品代码未改）→ 详见 `proven_red.json` 与 `proven_red_baseline_*.txt`。

| 用例 | 基线红型 | 退出码 | 基线证据摘要 |
|---|---|---|---|
| `step_roundtrip_rel_error_below_1e6` | **运行期 FAIL** | 101 | in-memory 373,544.301875 → 重解析 374,601.374213（**+2.829845e-3**），`validate_closed_manifold = Err("Edge 175 start point mismatch: dist=12.5400 > tol=0.0500")`、`watertight=false` |
| `volume_triangulates_consistently` | **编译期 FAIL** + 基线行为探针 | 101 | `error[E0432]: unresolved imports aether_kernel::FacetTolerance, FacetToleranceReport`；`E0599: no method named set_facet_tolerance / facet_tolerance_report / facet_tolerance`（共 11 errors）。探针：圆柱 r12 Δ=−**4.107285e-3**（STL 22,526.56 vs 报告 22,619.47）；loft 叶片 Δ=+**1.037891e-1**（20 三角，STL 128,640 vs 报告 116,544）；r500 Δ=−4.107248e-3 |
| `facet_tolerance_is_reported` | **编译期 FAIL** + 基线行为探针 | 101 | 同上编译错误；探针：r500 环 **40** 个点、最大弦偏差 **1.541333 mm**；r12 也是固定 40 段（0.036992 mm）；基线无任何容差字段/API |

> 说明：A06/A07 的验收用例必须使用新增的可配置容差/报告 API（那正是交付物本身），所以基线是编译期红；为避免"编译不过就算红"的空泛，另用只依赖基线 API 的探针（`baseline_probe_a06_a07.rs`）把基线到底错多少量化到具体数字（上表），并保留原始日志。

## 4. 影响面

改动文件（4 个产品文件 + 1 个新测试 + 证据）：
`crates/aether-kernel/src/exact_tessellator.rs`（+439/−72：FacetTolerance/Report、容差驱动采样与网格、散度积分体积、实测弦偏差）、`crates/aether-kernel/src/tessellator.rs`（+81：kernel 容差状态/报告、交付三角化通道接入 snapshot 与 `solid_mesh`）、`crates/aether-kernel/src/step_parser.rs`（+66/−30：圆弧/椭圆参数的解析修复，A08 根因）、`crates/aether-kernel/src/lib.rs`（+5：re-export）；新增 `crates/aether-kernel/tests/wp_s8_delivery_consistency.rs`（4 条验收）；`docs/evidence/waves/WP-S8/**`、`docs/evidence/gate_s/case_change_records/WP-S8.json`。

- **未碰契约**：`aether-contracts`、`docs/evidence/T15.0b_contract.md` 零改动。A07 的容差报告因此挂在**内核句柄**（`HybridGeometryKernel::facet_tolerance_report`）而不是 snapshot 字段 —— 与 WP-S2 记录的 D17 接入缺口同源，见 §5-1。
- **未改 `tools/gate_s/**`**；Gate-S 用例与断言变更只以草案 + case_change_record 形式提交（§1-5）。
- **未改任何既有测试**：无删除、无 skip/ignore、无放宽断言、无期望值改动，因此 `docs/evidence/baseline_changes/ledger.jsonl` **无需追加行**。合并树 `cargo test -p aether-kernel` 84 passed / 0 failed（master 既有测试 + 4 条新增）。
- **既有语义变化（均有验收钉住，全部朝"交付真实"方向）**：
  1. 交付网格（snapshot `main_solid_mesh`、`solid_mesh`/STL/3MF）改为从 `exact_brep` 按容差重新三角化（此前是操作时留下的历史网格）。平面几何结果不变；曲面在大半径（>~100 mm 圆）与 B-spline 面上网格变密/变细；`tessellate_exact_brep_to_solid`（历史内部路径）与 `chord_refined_tessellation`（checked 回退）语义保留。
  2. `step_parser` 对圆弧/椭圆不再把参数归一化到 `[0,2π)`：这是修复 A08 的必要条件；所有既有 STEP 往返测试（`step_ap242_roundtrip`、`shell_export_honesty` 等）在合并树全绿。
  3. snapshot 体积本身未改（仍是解析权威值）；改变的是**交付网格**与**报告字段**。
- **新增公开 API（纯增量）**：`exact_tessellator::{FacetTolerance, FacetToleranceReport, mesh_divergence_volume, tessellate_exact_brep_with_facet_tolerance, MAX_FACET_SEGMENTS_PER_CURVE}`；`HybridGeometryKernel::{facet_tolerance, set_facet_tolerance, facet_tolerance_report}`；`aether_kernel::{FacetTolerance, FacetToleranceReport}` re-export。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **A07 的"snapshot 字段"出口未落地（需要契约决策）**：`ConstructiveStepSnapshot` 在 `aether-contracts`，不在本 WP 的写范围（红线：不碰契约）。当前报告通道 = 内核 API `facet_tolerance_report(handle)`（返回 requested/applied/measured/双体积/相对误差）。若要让 HTTP `/api/evaluate` 与 MCP 快照直接可见，需要一次 `aether-contracts` 变更（`#[serde(default)] pub facet_tolerance: Option<...>`；会牵动约 14 处结构体字面量）。建议由后续契约/WP-S12 类工作包统一接入（与 WP-S2 §5-1 的 D17 缺口同批处理）。**需要 Lead 决策：是否单开一个契约小 WP**。
2. **Gate-S 黑盒用例暂时无法表达 A06/A07/A08**：现有 `C-AUDIT-A06-loft-stl` 的 `roundtrip_rel_tol: 1e-6` 在**默认 0.05 mm 弦高**下物理上不可达（0.05 mm 弦本身就带 ~1e-3 体积差）；A08 需要产品有 STEP 导入入口（register M04/M05 目前没有），A07 需要导出端点接受 `facet_chord_tol_mm` 参数。已交 `docs/evidence/waves/WP-S8/gate_s_case_draft.json` + `docs/evidence/gate_s/case_change_records/WP-S8.json` 说明建议的用例与两个建议新断言类型；**需要 Lead 决定**由 gate 所有者落地（本 WP 不碰 `tools/gate_s/**`）。
3. **自由曲面（B-spline）面在极紧容差下的"实测弦偏差"可能高于请求值**：曲面片的 4 角四边形三角化存在对角弦；对 S7b 叶片，请求 1e-5 mm 时实测最大弦偏差 1.387e-2 mm（体积仍收敛到 2.06e-7）。报告如实上报实测值（`within_requested_tolerance() = false`），**不谎称达标**。这是网格三角化方式的已知限制（对角弦 + 4 角参数化），不是体积通道问题。若要"任意自由曲面也满足极紧弦高"，需要曲面细分/各向异性重网格化（WP-K4 类工作）。
4. **默认容差下 loft 的交付网格体积误差约 1.0e-3**（角度/参数化固定 16×16 下限所致；基线为 1.04e-1，改善 100 倍）。A06 判据 1e-6 通过**配置 1e-5 mm 容差**达成；默认容差下产品不会宣称 1e-6。若 Lead 要求"默认即 1e-6"，需要默认网格加密到数十万三角面（性能代价），不建议。
5. **OCCT 后端**：A07 的可配置容差/报告目前只在解析后端落地；OCCT 后端已有自己的 `Tessellation { deflection_angular, deflection_linear }` 但未接入 `facet_tolerance_report`（`aether-kernel-occt` 仅 io.rs 在写范围内，改 mesh.rs 属越界）。OCCT 的导出往返门（`export_roundtrip_gate`，1e-9）不受影响、合并树全绿。
6. **A08 的第三方 CAD 验证仍缺**（审计 P1-5 的"第三方 STEP 校验"）：本 WP 证明的是**自家 writer+parser 自洽**（3.7e-10）与流形闭合，未用第三方 CAD 复读；这属于 register M04/M05 的导入/互操作能力，不在本 WP。
