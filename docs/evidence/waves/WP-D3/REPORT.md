# WP-D3 报告 — 干涉窄相（M03 / 审计 P0-2）

- 分支：`task/WP-D3`（worktree `G:/newcad/.worktrees/WP-D3`）
- 代码/测试提交：`04a2389`（父 `20354e0` = 合并后 master）
- 基线（proven-red 用）：`20354e0`（worktree `G:/newcad/.worktrees/WP-D3-red`，detached HEAD；产品代码未改，只拷入基线探针）。补充证据：`git diff --stat 084826a 20354e0 -- crates/aether-assembly` 为空 —— P0-2 判据代码在两个 master 上逐字节相同，所以 084826a 与 20354e0 的探针测的是同一份产品代码，两份日志都保留。
- 合并：`git merge master`（20354e0）无冲突；master 未触碰 `crates/aether-assembly`。
- 证据目录：`docs/evidence/waves/WP-D3/`（proven_red.json、baseline 探针与日志、green 日志、measured_values.txt、gate_s_case_draft.json）+ `docs/evidence/gate_s/case_change_records/WP-D3.json`
- 报数（V3 §1 口径）：**`fixed = 1`**（M03 真做出能力：BVH + 三角形对窄相、实体最小距离、`mates.rs` 判据修复、结构化输出）；**`resolved = 0`**（没有用"拒绝/永远报无干涉"消解任何一条）；**`not_covered = 3`**（见 §5：任意形体精确布尔干涉体积、产品出口/Gate-S 黑盒落地、OCCT 后端路径）

## 1. 做了什么（逐条对应 WP-D3 动作 1–6）

| # | 动作 | 落地 |
|---|---|---|
| 1 | **干涉窄相：BVH + 三角形对求交（不是包围盒粗判）** | 新增 `crates/aether-assembly/src/interference.rs`：①每个实体建中位数分割 AABB 树（`TriBvh`，叶 4 三角形）；②**完整**三角形/三角形谓词 `tri_tri_intersect`：平面侧区间重叠（横穿，含"交线落在三角形边界边上"的退化情形）+ 共面 2D 重叠分支；③**体积确认**：只有当一个实体的采样表面点严格落在另一实体内部（距离 > 1e-6 mm）才判干涉 —— 因此"贴合接触"不误报、1 mm/50 mm 互穿必检出。旧判据只问"边是否严格穿过三角形内部"和"整件包含"，对平行面互穿（面平行或只在共享边界线相交）完全沉默，这就是 P0-2 的根因。 |
| 2 | **实体最小距离：面/三角形级** | `mesh_min_distance(_bvh)`：三角形对精确最小距离（6 个顶点-三角形 + 9 条边-边候选；相交即 0），两棵 BVH 分支定界剪枝；对称、与包围盒距离无关（frame+window 用例：包围盒完全嵌套→bbox 距离 0，实测最小间隙 2.000000 mm）。 |
| 3 | **修 `mates.rs` 判据** | `detect_world_aabb_clashes` 的窄相改为 `meshes_interfere`（BVH 三角形对 + 体积确认）；`containment_depth`（整件包含）、轴对齐盒子共面接触（depth 0.0）、无网格件的 AABB 回退三种既有语义保留。1 mm / 50 mm 互穿由 0 检出变为 1 检出，depth 仍是历史口径的 bbox 贯通量（1.0 / 50.0），不破坏既有消费方。 |
| 4 | **结构化输出** | `AssemblyGraph::interference_report() -> InterferenceReport`：`{interference_volume_mm3, min_distance_mm, min_distance_pair, pairs:[{a, b, triangles, triangles_capped, aabb_overlap_mm, penetration_depth_mm, interference_volume_mm3, volume_method, representation}], triangle_pairs, distance_accuracy, method}`。`triangles` = 真实相交三角形对数（检测证据，永不由 bbox 推出）；`min_distance_mm` 为 `Option`（少于两个实体时无定义）；无网格件标 `representation="bbox_only"` 且整报标 `distance_accuracy="partial_bbox_fallback"`。体积：一实体完全包含时用网格散度定理**精确**值（`exact_inner_mesh_volume`），否则为 AABB 交集的确定性 16³ 分层采样（`stratified_aabb_sample`，两个 duty 用例的 AABB 交集本身整体在双方内部 → 采样值精确）。 |
| 5 | **不误报/不永远报无** | 正例：1 mm、50 mm、10 mm 全部检出且带 `triangles > 0`；负例：0.5 mm 间隙静默（基线探针同一运行验证）、2 mm 间隙 + AABB 完全重叠静默、面贴合（gap=0）不判干涉、共面接触仍按既有语义记 depth 0.0。 |
| 6 | **Gate-S 用例草案 + case_change_record** | `docs/evidence/waves/WP-D3/gate_s_case_draft.json`（6 条草案：1 mm、50 mm、2 mm 实体距离、bbox 反例、接触非干涉、chassis 无假阳性）+ `docs/evidence/gate_s/case_change_records/WP-D3.json`（含对 `B-F-min-distance` / `B-F-interference-injected` / `B-F-interference-nominal` 三条既有用例的修改建议与依据）。**未改 `tools/gate_s/**`**（红线）。 |

## 2. 完成判据自检（命令 + 实测值）

| 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|
| `plate_overlap_1mm_detected` 绿 | PASSED。两块 100×100×10 平板同footprint、沿 z 互穿 1 mm（最难的平行面形态）：`pairs=1`、**相交三角形对=36**（窄相证据）、`penetration_depth=1.000000000 mm`、`interference_volume=10,000.000000 mm³`（解析值 1×100×100=10,000）、`min_distance=0`；`mates.rs` 的 `clashes=[("PlateA","PlateB",1.0)]` | `cargo test -j 1 -p aether-assembly --test wp_d3_interference` | **通过** |
| `plate_overlap_50mm_detected` 绿 | PASSED。两个 100 mm 立方体三轴各 +50 mm（审计用例 3）：`pairs=1`、**相交三角形对=18**、`depth=50.000000000 mm`、`volume=125,000.000000 mm³`（50³）、`clashes=[("CubeA","CubeB",50.0)]` | 同上 | **通过** |
| `entity_distance_is_min_gap` 绿 | PASSED。两块平板间隙 2 mm：`min_distance=2.000000 mm`（判据 1e-6）、`pairs=0`、`interference_volume=0.0`、`distance_accuracy=exact_triangle_mesh`；同一报告在 **AABB 完全重叠**的 frame+window 用例上仍给 `2.000000 mm`（bbox 距离为 0 → 证明是面/三角形级） | 同上 | **通过** |
| 三条都有 proven-red（基线 master 红） | 有，见 §3：1 mm/50 mm 为**运行期红**（公开 API 探针：0/0 vs 期望 1/1，exit 101）；实体距离为**编译期红**（master 无实体-实体距离 API）+ 可编译探针记录"无 API、2 mm 间隙不可测"的行为性缺失 | 见 §3 | **通过** |
| `cargo test -j 1 -p aether-assembly` 全绿 | 合并树：**37 passed / 0 failed**（lib 单测）+ **8 passed / 0 failed**（`wp_d3_interference` 验收） | `cargo test -j 1 -p aether-assembly` | **通过** |
| 相关 kernel 测试全绿 | 合并树 `cargo test -j 1 -p aether-kernel`：**92 passed / 0 failed / 24 个 test 二进制**（本 WP 未改 kernel，作为回归门跑） | `cargo test -j 1 -p aether-kernel` | **通过** |
| 既有测试一个不少 | 基线 20354e0 `-p aether-assembly` = **28 passed / 0 failed**；合并树 = 37 + 8 → 增量恰好是 **9 条新单测 + 8 条新验收**，无删除、无 skip/ignore、无断言放宽、无期望值改动 | 基线 `G:/newcad/target/wt/WP-D3-red/_logs/baseline_assembly_suite_20354e0.txt` | **通过** |
| 相关 app 回归（窄相换了引擎，真实 CAD 不许冒出假干涉） | `--test chassis_boundary_eval` **1 passed**（静态/jounce/steer/车身贴合 clashes 全 0）、`--test phase6_app_wiring_eval` **8 passed**、`--test capability_boundary_eval` **1 passed** | 见 §4 日志 | **通过** |
| fmt / clippy | `cargo fmt --all -- --check` exit 0；`cargo clippy -p aether-assembly --all-targets -- -D warnings` exit 0 | 见证据日志 | **通过** |

日志：`acceptance_tests_green.txt`、`assembly_suite_green_merged.txt`、`kernel_suite_green_merged.txt`、`app_chassis_green.txt`、`app_phase6_green.txt`、`app_capability_green.txt`、`fmt_check_green.txt`、`clippy_assembly_green.txt`、`measured_values.txt`；基线对照 `baseline_assembly_suite_20354e0.txt`（28 passed）。

## 3. proven-red（基线 commit / 用例名 / 修复前输出摘要）

基线 `20354e0`（`G:/newcad/.worktrees/WP-D3-red`，产品代码未改）→ 详见 `proven_red.json` 与 `proven_red_baseline_probe_20354e0.txt`。

| 用例 | 基线红型 | 退出码 | 基线证据摘要 |
|---|---|---|---|
| `plate_overlap_1mm_detected` | **运行期 FAIL** | 101 | 基线探针（只用 master 公开 API `solve_mates -> clashes`）：`overlap_x_1mm: clashes=0`、`overlap_y_1mm: clashes=0`、`plate_stack_overlap_1mm: clashes=0`——审计 P0-2 表逐行复现 |
| `plate_overlap_50mm_detected` | **运行期 FAIL** | 101 | 同一运行：`overlap_3axis_50mm: clashes=0`；同run 对照 `overlap_3axis_10mm: clashes=1 (10.0)`、`gap_0_5mm: clashes=0` —— 探针有判别力，不是坏仪器 |
| `entity_distance_is_min_gap` | **编译期 FAIL** + 行为缺失探针 | 101 | 验收文件在 master 上无法编译（`interference_report` → `unresolved import aether_assembly::interference`）；可编译探针记录：`MateSolveReport` 只有 `clashes: Vec<(String,String,f64)>`（bbox 贯通量、无距离字段），2 mm 间隙时 `clashes=0` 且**任何 master API 都给不出 2 mm 这个数**（内核只有逐点 `BrepMeshDistanceIndex::unsigned_distance`，MCP 只有 point-to-point） |

> 说明：1 mm / 50 mm 的验收断言本身也断言 `triangles > 0`（窄相证据），它在 master 上同样是红的（结构体无该字段），但为让 proven-red 有**运行期**证据，另写了只依赖 master 公开 API 的探针（`baseline_probe_m03.rs`）把"0 检出"量化成具体数字并保留原始日志。

## 4. 影响面

改动文件（3 个产品文件 + 2 个新测试文件 + 1 个 dev-dependency + 证据）：
`crates/aether-assembly/src/interference.rs`（新增 1391 行：BVH、三角形谓词、距离、体积、结构化报告、9 条单测）、`crates/aether-assembly/src/mates.rs`（+55/−86：窄相换引擎、`interference_report()` 出口、删除被取代的严格穿刺三件套）、`crates/aether-assembly/src/lib.rs`（+1 行：`pub mod interference`）、`crates/aether-assembly/tests/wp_d3_interference.rs`（新增 323 行 / 8 条验收）、`crates/aether-assembly/Cargo.toml`（+3：`[dev-dependencies] serde_json`，lock 仅 +1 行且 serde_json 已在 lock 中）；证据 `docs/evidence/waves/WP-D3/**`、`docs/evidence/gate_s/case_change_records/WP-D3.json`。

- **未碰契约**：`aether-contracts`、`docs/evidence/T15.0b_contract.md` 零改动。
- **未碰 `tools/gate_s/**`**；Gate-S 用例与断言变更只以草案 + case_change_record 形式提交（§1-6）。
- **未改任何既有测试**：无删除、无 skip/ignore、无放宽断言、无期望值改动 → `docs/evidence/baseline_changes/ledger.jsonl` **无需追加行**。
- **kernel 未改**：装配件本来就带 `local_triangles`（app 的 `solid_local_triangles` 已把 `BRepSolid` 经弦高细化三角化转成三角面），所以 WP-D3 不需要"导出三角形数据"的 kernel 改动；`crates/aether-kernel/**` 零改动（任务书允许但非必需，取最小改动面）。
- **既有语义变化（全部由验收/回归钉住）**：
  1. `mates.rs` 的窄相从"严格边穿刺"换成"BVH 三角形对 + 体积确认"：**更宽的检出**（平行面互穿 1/50 mm）但**不误报**（面贴合、2 mm 间隙、AABB 嵌套间隙都静默）。真实 82 件底盘回归 `chassis_boundary_eval` 仍是 0 clash（`app_chassis_green.txt`）。
  2. `clashes` 的 depth 仍是历史口径（bbox 最小贯通量），containment depth、共面接触 depth 0.0 的既有断言原样通过（28 → 37 全绿）。
  3. 旧的无网格件 AABB 回退在 `clashes` 里保留，但结构化报告里标 `bbox_only`，不再冒充精确干涉。
- **新增公开 API（纯增量）**：`aether_assembly::interference::{Tri, Aabb, TriBvh, tri_tri_intersect, tri_tri_distance, point_tri_distance_sq, mesh_volume, mesh_min_distance(_bvh), mesh_min_distance, meshes_interfere, evaluate_pair(_bvh), PairEvaluation, PartMesh, InterferencePair, InterferenceReport, interference_report}`；`AssemblyGraph::interference_report()`。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **任意形体的"精确"干涉体积未交付（not_covered 1）**：只有"一实体完全包含另一实体"用网格散度定理精确；其余用 AABB 交集 16³ 分层采样（`volume_method` 如实标注）。两个 duty 用例的 AABB 交集整体落在双方内部，所以采到的 10,000 / 125,000 mm³ 是精确值；但任意互穿形状（如斜面、圆柱对圆柱）会有采样误差（分辨率 ~6% 边长）。真正精确需要布尔交 + 重网格，属内核布尔能力（与 WP-K11 性能同类），不建议塞进本 WP。**需要 Lead 决定：干涉体积是否要求精确到某个容差；若是，单开布尔求交小 WP。**
2. **产品出口 / Gate-S 黑盒落地缺口（not_covered 2）**：结构化报告目前只在库层（`AssemblyGraph::interference_report`）。MCP（`aether_measure_spatial_distance` 只有 point_a/point_b；无 `aether_check_interference`）/ HTTP / CLI 都没有装配干涉出口，DSL 也还没有装配入口（WP-D2）；`aether-mcp`、`aether-app` 不在 WP-D3 写范围。已交 6 条 Gate-S 草案 + 3 条既有用例修改建议（`gate_s_case_draft.json` / `case_change_records/WP-D3.json`），其中 chassis 无假阳性那条**今天就能跑**（`cli`+`cli_ok`）。**需要 Lead 决定：由哪个 WP（MCP/HTTP 出口 + WP-D2 装配入口）把这条链打通，并让 gate 所有者落地草案。**
3. **OCCT 后端未覆盖（not_covered 3）**：本 WP 的窄相吃三角网格，与后端无关；但 `occt` feature 下 `AutoKernel` 的装配/干涉路径未单独验证（WP-D3 只跑默认解析后端，`aether-kernel-occt` 不在写范围）。若 Lead 要求 OCCT 也过这三条判据，需要一次 `--features occt` 的装配夹具（属 WP-K5 类工作）。
4. **精度/性能口径**：`PLANE_EPS_MM=1e-7`、体积确认阈值 `CONTACT_EPS_MM=1e-6`、三角形对计数上限 50,000、深度采样上限 4,096 三角形/实体、体积采样 16³ —— 都是常量，写死在模块里并有文档注释。超大网格（>10 万三角形）重叠时依赖计数上限保护，`triangles_capped` 会如实上报。**需要 Lead 确认这套默认值是否要参数化**（当前 YAGNI）。
5. **`clashes` 与结构化报告在"贴合接触"上的语义差异**：`clashes` 保留历史行为（轴对齐盒子共面接触 → 1 条 depth 0.0 记录）；`interference_report` 认为接触不是干涉（pairs 为空、min_distance=0）。两者都有测试钉住并有文档说明；如果产品希望 `clashes` 也区分"接触/干涉"，需要一次 API 语义变更（会影响 82 件底盘打印口径）。
