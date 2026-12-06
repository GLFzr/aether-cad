# WP-D3 报告 — 干涉窄相（M03 / 审计 P0-2）

- 分支：`task/WP-D3`（worktree `G:/newcad/.worktrees/WP-D3`）
- 提交：`04a2389`（窄相 + `mates.rs` 判据 + 结构化报告）、`837df17`（首轮证据）、**`f66944c`（审查 B1/B2 修复）**、`a335c76`（审查修复证据）、**`af150dc`（follow-up：0.5 mm 判定收紧 + 贴合包含语义）**；合并 `master`：`0313591`（master `cd3e41b`）、`0402643`（master `67224f2`，WP-S9 DFM 合并）、**`c75b893`（Lead 合并 WP-D3 到 master；本分支已 fast-forward 到该提交）**
- 基线（proven-red 用）：`cd3e41b`（worktree `G:/newcad/.worktrees/WP-D3-red`，detached HEAD；产品代码未改，只拷入基线探针）。补充：`git diff --stat 084826a cd3e41b -- crates/aether-assembly` 为空 —— P0-2 判据代码在 084826a/20354e0/cd3e41b 三个 master 上逐字节相同，三批探针测的是同一份产品代码。
- 证据目录：`docs/evidence/waves/WP-D3/`（REPORT.md、REVIEW.md、proven_red.json、baseline 探针与日志、green 日志、measured_values.txt、gate_s_case_draft.json）+ `docs/evidence/gate_s/case_change_records/WP-D3.json`
- 报数（V3 §1 口径）：**`fixed = 1`**（M03 真做出能力：BVH + 三角形对窄相、整件包含、实体最小距离、`mates.rs` 判据修复、结构化输出）；**`resolved = 0`**（没有用"拒绝/永远报无干涉"消解任何一条）；**`not_covered = 3`**（见 §5：任意形体精确干涉体积、产品出口/Gate-S 黑盒落地、OCCT 后端路径）

## 1. 做了什么（逐条对应 WP-D3 动作 1–6 + 审查 B1/B2）

| # | 动作 | 落地 |
|---|---|---|
| 1 | **干涉窄相：BVH + 三角形对求交（不是包围盒粗判）** | 新增 `crates/aether-assembly/src/interference.rs`：①每个实体建中位数分割 AABB 树（`TriBvh`，叶 4 三角形）；②**完整**三角形/三角形谓词 `tri_tri_intersect`：平面侧区间重叠（横穿，含"交线落在三角形边界边上"的退化情形）+ 共面 2D 重叠分支；③**体积确认**：只有当一个实体的采样表面点严格落在另一实体内部（距离 > 1e-6 mm）才判干涉 —— 因此"贴合接触"不误报、1 mm/50 mm 互穿**在本验收几何上**必检出（采样法对任意形体不构成严格证明，见 §5-4）。旧判据只问"边是否严格穿过三角形内部"和"整件包含"，对平行面互穿（面平行或只在共享边界线相交）完全沉默，这就是 P0-2 的根因。 |
| 2 | **实体最小距离：面/三角形级** | `mesh_min_distance(_bvh)`：三角形对精确最小距离（6 个顶点-三角形 + 9 条边-边候选；相交即 0），两棵 BVH 分支定界剪枝；对称、与包围盒距离无关（frame+window 用例：包围盒完全嵌套→bbox 距离 0，实测最小间隙 2.000000 mm）。 |
| 3 | **修 `mates.rs` 判据** | `detect_world_aabb_clashes` 的窄相改为 `evaluate_pair`（BVH 三角形对 + 体积确认 + 包含探测）：1 mm / 50 mm 互穿由 0 检出变为 1 检出，depth 仍是历史口径的 bbox 贯通量（1.0 / 50.0）；整件包含（**不与外壳表面贴合**的情形）用**包含余量**（与旧 `containment_depth` 同值，既有单测 `test_containment_without_piercing_is_detected_as_clash` 期望 40 mm 原样通过）；**包含且表面贴合**（共面/相切）时存在三角接触，走表面互穿分支（`containment=false`、depth=采样深度、体积仍为内件体积），语义由 `contained_but_touching_is_reported_through_the_surface_branch` 钉住（见 §6-R4.3）；轴对齐盒子共面接触（depth 0.0）、无网格件 AABB 回退语义保留。被取代的 `containment_depth`/`mesh_fully_inside`/`ray_crosses_triangle` 等重复实现已删除（包含逻辑统一到 `interference.rs`）。 |
| 4 | **结构化输出** | `AssemblyGraph::interference_report() -> InterferenceReport`：`{interference_volume_mm3, min_distance_mm, min_distance_pair, pairs:[{a, b, triangles, containment, triangles_capped, aabb_overlap_mm, penetration_depth_mm, interference_volume_mm3, volume_method, representation}], triangle_pairs, distance_accuracy, method}`。`triangles` = 真实相交三角形对数（检测证据，永不由 bbox 推出）；`min_distance_mm` 为 `Option`；无网格件标 `representation="bbox_only"` 且整报标 `distance_accuracy="partial_bbox_fallback"`。体积：包含对用网格散度定理**精确**内件体积（`exact_inner_mesh_volume`），表面互穿用 AABB 交集确定性 16³ 分层采样（`stratified_aabb_sample`，两个 duty 用例的 AABB 交集整体在双方内部 → 采样值精确）。 |
| 5 | **不误报/不永远报无** | 正例：1 mm、50 mm、10 mm 全部检出且带 `triangles > 0`（1 mm/50 mm 用例在**本验收几何上**必然检出）；负例：0.5 mm 间隙静默（`gap_0p5mm_not_detected` 交付验收，含 10 mm 正例控制）、2 mm 间隙 + AABB 完全重叠静默、面贴合（gap=0）不判干涉、共面接触仍按既有语义记 depth 0.0。 |
| 6 | **审查 B1（高）：整件包含漏报** | `evaluate_pair_bvh` 在"三角形接触对为空"时增加**包含探测**（AABB 包含 + 射线奇偶"采样点全在对方材料内"）：命中则返回 `PairEvaluation{containment:true, triangles:0, penetration_depth_mm=包含余量, interference_volume_mm3=内件精确网格体积, volume_method="exact_inner_mesh_volume"}`。报告对包含对报 `min_distance=0`（材料重叠），`mates.rs` 同一窄相给出同值 depth。Outer=100³、Inner=[25,75]³ 实测：`pairs=1、containment=true、triangles=0、depth=25.0、volume=125,000（精确）、min_distance=0、clashes=[(Outer,Inner,25)]`。原先"包含体积分支在表面相交门槛之后不可达"的死代码已删除，模块文档/字段注释与 REPORT 修正一致。 |
| 7 | **审查 B2（中）：0.5 mm 负例进验收** | 新增 `gap_0p5mm_not_detected`：0.5 mm 间隙 → `pairs=[]、triangle_pairs=0、volume=0、min_distance=0.5、clashes=[]`；同测试带 **10 mm 角部重叠正例控制**（`pairs=1、depth=10.0、volume=1,000`），证明"0.5 mm 静默"是判别结果而不是死检测器。另新增 `contained_body_is_reported_with_exact_volume`（B1 的交付验收）。 |
| 8 | **Gate-S 用例草案 + case_change_record** | `docs/evidence/waves/WP-D3/gate_s_case_draft.json`（8 条草案：1 mm、50 mm、2 mm 实体距离、bbox 反例、接触非干涉、**整件包含**、**0.5 mm 负例**、chassis 无假阳性）+ `docs/evidence/gate_s/case_change_records/WP-D3.json`（含对 `B-F-min-distance` / `B-F-interference-injected` / `B-F-interference-nominal` 三条既有用例的修改建议与依据）。**未改 `tools/gate_s/**`**（红线）。 |

## 2. 完成判据自检（命令 + 实测值）

| 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|
| `plate_overlap_1mm_detected` 绿 | PASSED。两块 100×100×10 平板同 footprint、沿 z 互穿 1 mm（最难的平行面形态）：`pairs=1`、**相交三角形对=36**、`containment=false`、`depth=1.000000000 mm`、`volume=10,000.000000 mm³`（解析 1×100×100）、`min_distance=0`；`clashes=[("PlateA","PlateB",1.0)]` | `cargo test -j 1 -p aether-assembly --test wp_d3_interference` | **通过** |
| `plate_overlap_50mm_detected` 绿 | PASSED。两个 100 mm 立方体三轴各 +50 mm（审计用例 3）：`pairs=1`、**三角形对=18**、`depth=50.000000000 mm`、`volume=125,000.000000 mm³`（50³）、`clashes=[("CubeA","CubeB",50.0)]` | 同上 | **通过** |
| `entity_distance_is_min_gap` 绿 | PASSED。两块平板间隙 2 mm：`min_distance=2.000000 mm`（判据 1e-6）、`pairs=0`、`volume=0.0`、`distance_accuracy=exact_triangle_mesh`；AABB 完全嵌套的 frame+window 用例仍给 `2.000000 mm`（bbox 距离 0 → 面/三角形级） | 同上 | **通过** |
| `contained_body_is_reported_with_exact_volume` 绿（审查 B1） | PASSED。Outer=100³ ⊃ Inner=[25,75]³：`pairs=1`、`containment=true`、`triangles=0`、`depth=25.0`、`volume=125,000.000000`（`exact_inner_mesh_volume`，即内件精确体积 50³）、`min_distance=0`；`clashes=[("Outer","Inner",25.0)]`（与包含余量一致） | 同上 | **通过** |
| `gap_0p5mm_not_detected` 绿（审查 B2） | PASSED。0.5 mm 间隙：`pairs=[]、triangle_pairs=0、volume=0.0、min_distance=0.5`、`clashes=[]`；判定已收紧为 `|gap-0.5| < 1e-6`（旧 OR 支也接受 gap≈0，会把「塌成接触」放过）；同测试 10 mm 角部正例控制：`pairs=1、depth=10.0、volume=1,000`（现同时断言 volume=1000） | 同上 | **通过** |
| 三条必过判据 + 两条审查新增都有 proven-red（基线 master / 修复前 tip 红） | 有，见 §3：1 mm/50 mm 为**运行期红**（公开 API 探针：0/0，exit 101）；实体距离**编译期红**+行为缺失；B1 **修复前 tip（837df17）运行期红**（`pairs=0、volume=0、min_distance=25`）；B2 **master cd3e41b 运行期红**（判别失败：0.5 mm 间隙=0 与 1 mm 互穿=0 不可区分） | 见 §3 | **通过** |
| `contained_but_touching_is_reported_through_the_surface_branch` 绿（审查 R4.3） | PASSED。Outer=100³、Inner=[20,80]²×[0,50]（底面贴壳底）：`pairs=1`、`containment=false`、`triangles>0`、`depth=20.0`、`volume=180,000`（=内件体积，数值正确）、`clashes depth=50`；语义注释写进 `evaluate_pair_bvh` | 同上 | **通过** |
| `cargo test -j 1 -p aether-assembly` 全绿 | 收尾合并树（`c75b893`）：**39 passed / 0 failed**（lib 单测）+ **11 passed / 0 failed**（`wp_d3_interference` 验收） | `cargo test -j 1 -p aether-assembly` | **通过** |
| 相关 kernel 测试全绿 | 合并树 `cargo test -j 1 -p aether-kernel`：**92 passed / 0 failed / 24 个 test 二进制** | `cargo test -j 1 -p aether-kernel` | **通过** |
| 既有测试一个不少 | 基线 `-p aether-assembly` = **28 passed / 0 failed**；收尾合并树 = 39 + 11 → 增量 = **本 WP 10 条新单测 + 11 条新验收**（9 条窄相/距离 + 1 条包含；8 条首轮验收 + 2 条审查新增 + 1 条贴合包含）+ master WP-S9 带来的 1 条 DFM 测试；无删除、无 skip/ignore、无断言放宽、无期望值改动；`mates.rs` 既有包含单测（期望 40 mm）原样通过 | 基线日志 `G:/newcad/target/wt/WP-D3-red/_logs/*` | **通过** |
| 相关 app 回归（窄相换了引擎，真实 CAD 不许冒出假干涉） | `--test chassis_boundary_eval` **1 passed**（30.14 s，与首轮同耗时；静态/jounce/steer/车身贴合 clashes 全 0）、`--test phase6_app_wiring_eval` **8 passed**、`--test capability_boundary_eval` **1 passed** | 见证据日志 | **通过** |
| fmt / clippy | `cargo fmt --all -- --check` exit 0；`cargo clippy -p aether-assembly --all-targets -- -D warnings` exit 0 | 见证据日志 | **通过** |

日志：`acceptance_tests_green.txt`（**已重生成，11 条**）、`assembly_suite_green_merged.txt`（39+11，收尾合并树 `c75b893`）、`kernel_suite_green_merged.txt`、`app_*_green.txt`、`fmt_check_green.txt`、`clippy_assembly_green.txt`、`measured_values.txt`（B1/B2 修复后重生成）。

## 3. proven-red（基线 commit / 用例名 / 修复前输出摘要）

| 用例 | 基线 | 红型 | 退出码 | 基线证据摘要 |
|---|---|---|---|---|
| `plate_overlap_1mm_detected` | master `cd3e41b` | **运行期 FAIL** | 101 | 探针（只用 master 公开 API `solve_mates -> clashes`）：`overlap_x_1mm: clashes=0`、`overlap_y_1mm: clashes=0`、`plate_stack_overlap_1mm: clashes=0` —— 审计 P0-2 表逐行复现 |
| `plate_overlap_50mm_detected` | master `cd3e41b` | **运行期 FAIL** | 101 | 同 run：`overlap_3axis_50mm: clashes=0`；对照 `overlap_3axis_10mm: clashes=1 (10.0)`、`gap_0_5mm: clashes=0` —— 探针有判别力 |
| `entity_distance_is_min_gap` | master `cd3e41b` | **编译期 FAIL** + 行为缺失 | 101 | 验收文件在 master 上无法编译（`interference_report` 未定义）；可编译探针：`MateSolveReport` 只有 bbox 贯通量 `clashes`，2 mm 间隙给不出任何距离值 |
| `contained_body_is_reported_with_exact_volume`（B1） | **修复前 tip `837df17`**（审查复现） | **运行期 FAIL** | 101 | `PRE-FIX containment: pairs=0 triangle_pairs=0 volume=0 min_distance=Some(25.0) accuracy=exact_triangle_mesh clashes=[("Outer","Inner",25.0)]` —— 结构化报告漏报整件包含，而 `clashes` 能报出；修复后同夹具 `pairs=1、containment=true、triangles=0、depth=25、volume=125,000、min_distance=0`。日志 `proven_red_containment_prefix.txt` |
| `gap_0p5mm_not_detected`（B2） | master `cd3e41b` | **运行期 FAIL**（判别失败） | 101 | `BASELINE gap_0p5mm_discrimination: gap_clashes=0 (correct: 0), overlap_clashes=0 (correct: 1)`：master 对 0.5 mm 间隙和 1 mm 互穿都给 0，"静默"不含信息；修复后 0.5 mm 静默 **且** 10 mm/1 mm 正例检出。日志 `proven_red_baseline_probe_cd3e41b.txt` |

> 说明：B2 的"0.5 mm 静默"单独看旧代码也是 0（侥幸），所以它不能单独构成行为性红；proven-red 用的是**判别式**（间隙静默 ∧ 互穿检出）——master 在同一运行里对 1 mm 互穿返回 0，该断言因此红；tip 全绿。B1 的 red 是修复前 tip 上的真实运行期红（审查给出的复现，本 WP 用独立探针复跑并保留日志）。

## 4. 影响面

改动文件（3 个产品文件 + 1 个新测试文件 + 1 个 dev-dependency + 证据）：
`crates/aether-assembly/src/interference.rs`（新增；窄相/距离/包含/体积/结构化报告 + 10 条单测）、`crates/aether-assembly/src/mates.rs`（窄相换引擎 + `interference_report()` 出口 + 删除被取代的重复包含/穿刺实现）、`crates/aether-assembly/src/lib.rs`（+1 行：`pub mod interference`）、`crates/aether-assembly/tests/wp_d3_interference.rs`（新增；11 条验收）、`crates/aether-assembly/Cargo.toml`（+3：`[dev-dependencies] serde_json`，lock 仅 +1 行且 serde_json 已在 lock 中）；证据 `docs/evidence/waves/WP-D3/**`（含 REVIEW.md）、`docs/evidence/gate_s/case_change_records/WP-D3.json`。

- **未碰契约**：`aether-contracts`、`docs/evidence/T15.0b_contract.md` 零改动。
- **未碰 `tools/gate_s/**`**；Gate-S 用例与断言变更只以草案 + case_change_record 形式提交（§1-8）。
- **未改任何既有测试**：无删除、无 skip/ignore、无放宽断言、无期望值改动 → `docs/evidence/baseline_changes/ledger.jsonl` **无需追加行**。
- **kernel 未改**：装配件本来带 `local_triangles`（app 的 `solid_local_triangles` 已把 `BRepSolid` 经弦高细化三角化转成三角面），`crates/aether-kernel/**` 零改动（任务书允许"仅导出三角形数据所需轻量改动"但非必需，取最小改动面）。
- **既有语义变化（全部由验收/回归钉住）**：
  1. `mates.rs` 窄相从"严格边穿刺"换成 `evaluate_pair`（BVH 三角形对 + 体积确认 + 包含探测）：**更宽的检出**（平行面互穿 1/50 mm、整件包含）但**不误报**（面贴合、0.5/2 mm 间隙、AABB 嵌套间隙都静默）。真实 82 件底盘 `chassis_boundary_eval` 仍 0 clash、耗时不变（30.14 s）。
  2. `clashes` 的 depth 口径不变：表面互穿 = bbox 最小贯通量；整件包含 = 包含余量（既有单测期望 40 mm 原样通过）。
  3. 无网格件的 AABB 回退在 `clashes` 里保留，结构化报告标 `bbox_only`。
- **新增公开 API（纯增量）**：`aether_assembly::interference::{Tri, Aabb, TriBvh, tri_tri_intersect, tri_tri_distance, point_tri_distance_sq, mesh_volume, mesh_min_distance(_bvh), meshes_interfere, evaluate_pair(_bvh), PairEvaluation, PartMesh, InterferencePair, InterferenceReport, interference_report}`；`AssemblyGraph::interference_report()`。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **任意形体的"精确"干涉体积未交付（not_covered 1）**：包含对用网格散度定理精确；表面互穿用 AABB 交集 16³ 分层采样（`volume_method` 如实标注）。两个 duty 用例的 AABB 交集整体落在双方内部，所以 10,000 / 125,000 mm³ 是精确值；但任意互穿形状（斜面、圆柱对圆柱）有采样误差（分辨率 ~6% 边长）。精确需布尔交 + 重网格，属内核布尔能力。**需要 Lead 决定：干涉体积是否要求精确到某个容差；若是，单开布尔求交小 WP。**
2. **产品出口 / Gate-S 黑盒落地缺口（not_covered 2）**：结构化报告目前只在库层。MCP（`aether_measure_spatial_distance` 只有 point_a/point_b；无 `aether_check_interference`）/ HTTP / CLI 都没有装配干涉出口，DSL 也还没有装配入口（WP-D2）；`aether-mcp`、`aether-app` 不在 WP-D3 写范围。已交 8 条 Gate-S 草案 + 3 条既有用例修改建议，其中 chassis 无假阳性那条**今天就能跑**（`cli`+`cli_ok`）。**需要 Lead 决定：由哪个 WP 打通 MCP/HTTP 出口 + WP-D2 装配入口，并让 gate 所有者落地草案。**
3. **OCCT 后端未覆盖（not_covered 3）**：窄相吃三角网格、与后端无关，但 `occt` feature 下的装配/干涉路径未单独验证（WP-D3 只跑默认解析后端，`aether-kernel-occt` 不在写范围）。若 Lead 要求 OCCT 也过这些判据，需要 `--features occt` 装配夹具（属 WP-K5 类工作）。
4. **检出/深度是采样依赖的（审查 N1）**：`deepest_penetration` 只对"相交三角形"的顶点+质心采样，再要求采样点严格在对方内部才判干涉；审查的 M3c 变异证明 1 mm 叠板一旦去掉质心样本就漏检。因此 1 mm/50 mm 的"必检出"只**在本验收几何 + 当前采样方案**上成立，不是任意形体的严格判据；模块文档与本节已如实披露。包含判定 `mesh_contained` 同样是采样判定（每实体 ≤4096 三角形 stride，顶点+质心，固定方向射线奇偶 + t 焊接），超大/病态网格理论上仍可能误判；该限制已写进模块文档。**需要 Lead 认可该采样口径**，或另开"任意薄互穿/严格包含"工作包（需布尔/精确穿透分析）。
5. **精度/性能常量**：`PLANE_EPS_MM=1e-7`、`CONTACT_EPS_MM=1e-6`、三角对计数上限 50,000、深度采样上限 4,096 三角形/实体、体积采样 16³ —— 写死在模块内并有文档注释；超大网格（>10 万三角形）重叠时依赖计数上限保护（`triangles_capped` 如实上报）。**需要 Lead 确认是否要参数化**（当前 YAGNI）。
6. **`clashes` 与结构化报告在"贴合接触"上的语义差异**：`clashes` 保留历史行为（轴对齐盒子共面接触 → 1 条 depth 0.0 记录）；`interference_report` 认为接触不是干涉（pairs 为空、min_distance=0）。两者都有测试钉住并有文档说明；若产品希望 `clashes` 也区分"接触/干涉"，需要一次 API 语义变更（会影响 82 件底盘打印口径）。

## 6. 审查（REVIEW.md）响应

| 审查项 | 处置 |
|---|---|
| **B1（高，阻塞）整件包含漏报** | **已修**：`evaluate_pair_bvh` 空接触分支加包含探测，输出 `containment=true` + 内件精确体积 + 包含余量 depth，报告对包含对给 `min_distance=0`；不可达的包含体积死分支与 `mates.rs` 重复实现删除；模块文档/字段注释/REPORT 一致。新验收 `contained_body_is_reported_with_exact_volume`；proven-red = 修复前 tip `837df17` 运行期红（`proven_red_containment_prefix.txt`）。 |
| **B2（中）0.5 mm 负例未进验收** | **已修**：新增 `gap_0p5mm_not_detected`（0.5 mm 静默 + `min_distance=0.5` + `clashes=[]`，并带 10 mm 角部正例控制）；proven-red = master `cd3e41b` 判别式红（`proven_red_baseline_probe_cd3e41b.txt`）。 |
| **N1（低）"必检出"措辞偏强** | **已改**：§1-1/§1-5/§5-4 改为"在本验收几何上必检出"，并明示采样依赖。 |
| **N2（低）体积断言不检验估算器精度** | 接受披露：§5-1 已说明两 duty 用例精确是构造性质；不宣称任意形状精确。 |
| **N3（信息）measured_values.txt 来自归一化前构建** | **已重生成**：`measured_values.txt` 现为 B1/B2 修复后构建输出（`volume=0.000000`，并含 containment/0.5 mm 行）。 |
| **N4（信息）改动面/依赖** | 与审查结论一致：无契约/Gate-S 改动，无既有断言变更，Cargo 变更为 test-only `serde_json`。 |
| **R4.1（非阻塞）`acceptance_tests_green.txt` 过期（8 条）** | **已修**：用 `cargo test -p aether-assembly --test wp_d3_interference` 重生成，现为 **11 passed** 的完整日志（follow-up `af150dc`）。 |
| **R4.2（非阻塞）0.5 mm gap 断言 OR 支偏宽** | **已修**：改为 `|gap-0.5| < 1e-6`（不再接受 gap≈0），10 mm 正例控制增加 `volume==1,000` 断言。 |
| **R4.3（非阻塞）包含且表面贴合走表面分支** | **已补**：`evaluate_pair_bvh` 增加语义注释；新验收 `contained_but_touching_is_reported_through_the_surface_branch`（`pairs=1、containment=false、triangles>0、depth=20、volume=180,000、clashes depth=50`）。 |
| **R4.4（非阻塞）`mesh_contained` 采样/奇偶残余风险** | **已披露**：模块文档明确写出 stride/4 采样点、定点方向射线奇偶 + 焊接，及「非穷尽证明」。 |
