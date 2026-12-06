# WP-D3 独立审查报告（REVIEW）

> **复审更新（2026-12-06，B1/B2 修复后，tip `9efed64` / master `67224f2`）见文末「复审」章；最终判定以文末为准（可信，0 阻塞）。**

- 审查对象：`task/WP-D3` @ `837df17`（父提交 `04a2389`），基线 `master` @ `20354e0`，worktree `G:/newcad/.worktrees/WP-D3`
- 审查代理：`rev-d3`（无项目历史记忆）；日期 2026-12-06
- 审查方式：只读代码 + 独立复跑判据 + 临时破坏性变异（每次变异后 `git checkout --` 还原，最终 `git status` 干净）+ 临时探针（用后删除）。**未提交、未改动任何交付代码/测试。** 唯一新增文件即本 REVIEW.md。
- 运行环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-D3`；`cargo -j 1`；所有输出重定向到文件后再读（日志在 `G:/newcad/target/tmp/review_logs/`，属构建目录，不入库）。

## ① 判定

**有条件可信（核心能力真实，但结构化报告有一处漏报、M03 要求的一个负例未进交付验收）。**

- 三条必过判据（`plate_overlap_1mm_detected`、`plate_overlap_50mm_detected`、`entity_distance_is_min_gap`）在 tip 上真实通过；数字与 REPORT 一致；且**破坏性验证证明这些断言确实钉住了 BVH 三角对窄相 / 面级最小距离 / mates.rs 判据**（见 §③）。
- 原 M03 症状（平行面互穿 1 mm 与 50 mm 都是 0 检出）在 `04a2389` 上确实修好：除交付用例外，我另跑 audit P0-2 的 x/y 偏移 1 mm 用例，tip 均给出 `pairs=1、triangles=36、depth=1.0、volume=10000、clashes=[(…,1.0)]`；基线 20354e0 用交付的证据源重建探针复跑，全部为 0（见 §②）。
- 阻塞项 **2 条**：
  1. **B1（高）**：`AssemblyGraph::interference_report()` 对“整件完全包含”（另一实体的表面完全在其内部、无表面相交）**漏报**：`pairs=[]、volume=0`，而 `clashes` 仍能报出；同时 `exact_inner_mesh_volume` 分支对“纯包含”不可达，与 REPORT §1-4 / 模块文档“包含时用散度定理精确体积”的表述不一致（详见 §④）。
  2. **B2（中）**：register M03 的 note 明确要求把“0.5 mm 间隙必须不检出”写成验收用例；交付的 `wp_d3_interference.rs` 没有该用例（只有 gap=0、2 mm 两个负例）。REPORT §1-5 用“基线探针同一运行验证”表述该负例，但基线探针跑在 master 上，不是 tip（我另用 tip 探针证实 0.5 mm 行为正确：`pairs=0, min_distance=0.5, clashes=[]`，但该行为未被交付测试钉住）。
- 其余为已如实披露的采样/精度限制或证据卫生问题（§④ N1–N4），不阻塞。

## ② 判据复跑表

复跑命令（均在 `G:/newcad/.worktrees/WP-D3`，环境变量按任务书设置）：

```
cargo test -j 1 -p aether-assembly --test wp_d3_interference
cargo test -j 1 -p aether-assembly
# 基线：在 G:/newcad/.worktrees/WP-D3-red @20354e0 用 CARGO_TARGET_DIR=G:/newcad/target/wt/WP-D3-red
```

| 判据 | REPORT 声称 | 本次复跑实测 | 结论 |
|---|---|---|---|
| `plate_overlap_1mm_detected` | depth 1.000 mm、vol 10,000、36 三角对 | **PASSED**；探针：`pairs=1, triangles=36, depth=1.000000000, volume=10000.000000, method=stratified_aabb_sample, repr=triangle_mesh, min_distance=0`；`clashes=[("PlateA","PlateB",1.0)]`；volume_method 与解析值 1×100×100=10,000 一致 | **通过（数字逐项吻合）** |
| `plate_overlap_50mm_detected` | depth 50、vol 125,000、18 三角对 | **PASSED**；探针：`pairs=1, triangles=18, depth=50.000000000, volume=125000.000000`；`clashes=[("CubeA","CubeB",50.0)]`；解析值 50³=125,000 | **通过（数字逐项吻合）** |
| `entity_distance_is_min_gap` | min_distance=2.000000 mm | **PASSED**；叠板 gap=2 → `2.0`；frame+window（AABB 完全嵌套、bbox 距离=0）→ 仍 `2.0`、`accuracy=exact_triangle_mesh` | **通过（面/三角形级，非 bbox）** |
| 交付套件（8 条验收） | 8 passed | `8 passed; 0 failed`（另跑：37 passed lib + 8 passed 集成 + 0 passed 空二进制） | 通过 |
| 基线既有测试不减少 | 28 passed @20354e0 | 基线实跑 **28 passed**；合并树 45 条测试名单逐一比对，基线 28 条全部保留，新增 9 条单测 + 8 条验收，无删除/无 ignore | 通过 |
| proven-red（1 mm/50 mm） | 运行期红、exit 101 | 在 WP-D3-red@20354e0 **用交付的 `baseline_probe_m03.rs` 重建并复跑**：x 1 mm=0、y 1 mm=0、3 轴 50 mm=0、plate stack 1 mm=0；同 run 对照 10 mm corner=1、0.5 mm gap=0 → 探针有判别力，exit 101 | 通过（红为真） |
| proven-red（实体距离） | 编译期红 + 行为缺失 | master 无 `interference` 模块/无实体-实体距离 API；可编译探针记录 2 mm gap 时 `clashes=0` 且无任何距离字段 | 通过（红为真） |
| `cargo fmt --all -- --check` | exit 0 | exit 0 | 通过 |
| `cargo clippy -p aether-assembly --all-targets -- -D warnings` | exit 0 | exit 0 | 通过 |
| app 回归（chassis / phase6 / capability） | 1 / 8 / 1 passed | 1 passed（30.14 s）、8 passed（0.46 s）、1 passed（8.17 s） | 通过 |
| 额外：audit P0-2 x/y 1 mm（交付款未覆盖） | 声称原症状修复 | tip 探针：x 偏移 1 mm → `pairs=1, triangles=36, depth=1.0, volume=10000, clashes=1.0`；y 同 | 通过（原症状确修好） |
| 额外：0.5 mm 负例（tip） | “静默” | tip 探针：`pairs=0, triangle_pairs=0, min_distance=0.5, clashes=[]`（行为正确，但交付测试未覆盖，见 B2） | 行为通过 / 覆盖缺失 |

环境：tip 复跑为增量编译（`Finished ... in 0.95s`），非缓存旧二进制；8 条验收执行 0.01 s。

## ③ 破坏性验证记录

所有变异均用脚本做**精确文本替换**，跑完立即 `git checkout -- <被改文件>` 还原，并复核 `git status --short` 为空；最后一轮恢复后重跑：验收 8/8、全包 37+8 全绿。

| # | 变异（临时，已还原） | 位置 | 实测结果 | 说明 |
|---|---|---|---|---|
| M1 | 把窄相判定改回 **bbox**：`evaluate_pair_bvh` 用 `bounds.axis_overlap` 判重叠、`triangles=0`、depth=bbox 重叠量 | `interference.rs:956-976` | **3 failed / 5 passed**：`plate_overlap_1mm` FAILED at `tests/wp_d3_interference.rs:104`（“got 0”）；`plate_overlap_50mm` FAILED at `:156`；**负例** `aabb_overlapping_but_clear_bodies_are_not_interference` FAILED at `:236`（把 2 mm 间隙误报成干涉） | 1 mm/50 mm 判据与反 bbox 负例都能抓住“退回 bbox” |
| M2 | 把 `min_distance` 改成 **bbox 距离**（`bounds.distance`） | `interference.rs:1182-1187` | **1 failed / 7 passed**：`entity_distance_is_min_gap` **仍 PASSED**（叠板 bbox 距离恰好也是 2.0）；`min_distance_is_triangle_level_not_bbox_distance` FAILED at `:259`（got 0） | 必过判据本身不区分 bbox；面级距离由反 bbox 用例钉住（交付已包含，可接受） |
| M3a | 体积采样精度 16³ → **1³** | `interference.rs:67` | **8/8 PASSED** | 两个 duty 用例的 AABB 交集整体在双方内部，任意分辨率都精确；该断言**不检验**估算器精度（REPORT §5-1 已披露估算性质） |
| M3b | 深度采样上限 4096 → 1 | `interference.rs:64` | **8/8 PASSED** | 同上，这两个用例的候选三角形数小于上限，降上限不触发 |
| M3c | 深度采样方案去掉三角形质心（第 4 个样本改为顶点） | `interference.rs:844-849` | **2 failed / 6 passed**：`plate_overlap_1mm` FAILED at `:97`（pairs=[]，漏检）；`interference_report_is_structured` FAILED at `:292`；50 mm 仍绿 | 1 mm 叠板检出**依赖质心采样**：这是采样法判据，不是“任意薄互穿必检出”的严格几何判据（见 N1） |
| M4 | 去掉“采样点严格在内部”的接触过滤（depth≤eps 仍算干涉） | `interference.rs:965-967` | **1 failed / 7 passed**：`parallel_plate_contact_is_not_interference` FAILED at `:271`（贴合板被报 28 对接触、depth=0） | “接触 ≠ 干涉”被钉住 |
| M5 | 把 mates.rs 窄相回滚为旧行为（`meshes_interfere` 恒 false，等价于旧 strict 判据在这两个几何上的输出，基线探针已证 0） | `mates.rs:643` | **2 failed / 6 passed**：`plate_overlap_1mm` FAILED at `:127`、`plate_overlap_50mm` FAILED at `:175`（`clashes=[]`）；两条的结构化报告断言仍绿 | mates.rs 判据修复被 clash 断言独立钉住，不只是报告 API 自证 |

结论：**M1/M4/M5 均能按要求变红，M3c 证明采样敏感性；M2/M3a/M3b 说明“必过判据”本身较窄（bbox 距离、采样分辨率对它们不敏感），但交付套件里的反 bbox 用例与 REPORT 披露补上了这层。**

## ④ 问题清单（按严重度）

**B1（高，阻塞）— 结构化报告对“整件包含”漏报，且包含体积分支不可达**

- 证据（tip 临时探针，用后删除）：`Outer=[0,100]³` 完全包含 `Inner=[25,75]³`（无表面相交）：
  `interference_report()` → `pairs=[]、triangle_pairs=0、interference_volume=0、min_distance=25.0、accuracy=exact_triangle_mesh`；而同一装配 `solve_mates` → `clashes=[("Outer","Inner",25.0)]`（旧包含语义仍在）。
- 代码：
  - `interference.rs:956-967`：`evaluate_pair_bvh` 先要求 `contacts.pairs > 0`（表面三角对相交），否则直接 `None`；纯包含时没有任何三角对相交 → 永远到不了后面的体积/深度判断。
  - `interference.rs:929-938`：`estimate_interference_volume` 的 `exact_inner_mesh_volume`（散度定理精确包含体积）只在 `contacts.pairs > 0` 之后才可能被调用；对“纯包含”这是死分支。只有“包含且表面接触”（例如内件与外壳共享角面）才会命中——我的探针里 `Outer` 与贴角 `Inner=[0,50]³` 得到 `pairs=1、volume=125000、method=exact_inner_mesh_volume`，而同样被完全包含但不贴面的 `Inner=[25,75]³` 却是 `pairs=0`。同一物理情形，报告结果取决于是否贴面，语义不一致。
  - `interference.rs:34-38`（模块文档）、`interference.rs:1124-1125`（`InterferenceReport.pairs` 字段注释 “Every interfering pair”）、`REPORT.md:17`（“一实体完全包含时用网格散度定理精确值”）与上述行为不符。
- 影响：结构化出口是 M03 的交付项之一（虽然 Gate-S/产品出口仍未接，见 §⑤）；未来产品出口/上层若用它判干涉，会把“小件完全在壳体内”报成无干涉、体积 0。`mates.rs` 的 `clashes` 仍能抓到包含（既有单测 `test_containment_without_piercing_is_detected_as_clash` 仍绿），所以是**新 API 的漏洞 + 文档不一致**，不是旧功能回归。
- 建议：在 `evaluate_pair_bvh` 的 `contacts.pairs==0` 分支增加包含判定（`aabb_contains`+`mesh_contained`，复用 `estimate_interference_volume` 的 `exact_inner_mesh_volume`，depth 用包含余量），或至少在 REPORT §5 明确写“结构化报告不报告无表面相交的整件包含，包含由 `clashes` 负责”，并同步改模块文档/字段注释。

**B2（中，阻塞/应补）— M03 要求的 0.5 mm 负例未进交付验收**

- `docs/evidence/plan_audit/register.json` M03.note：“必须把‘平板互穿 1/50 mm 必须检出、0.5 mm 间隙必须不检出’写成验收用例。”
- 交付的 `crates/aether-assembly/tests/wp_d3_interference.rs` 只有：gap=0（`:266`）、2 mm 间隙（`:185`、`:252`），**没有 0.5 mm**。
- `REPORT.md:18` 写“负例：0.5 mm 间隙静默（基线探针同一运行验证）”，但基线探针（`docs/evidence/waves/WP-D3/baseline_probe_m03.rs`）跑在 master `20354e0` 上，证明的是“旧代码静默”，不是 tip 行为；tip 行为我另用探针验证为正确（`pairs=0, min_distance=0.5, clashes=[]`），但未被交付测试钉住（对 1e-7 平面容差/0.5 边界的回归没有 CI 保护）。
- 建议：补一条 `gap_0p5mm_not_interference`（同时断言 `pairs.is_empty()`、`min_distance≈0.5`、`clashes.is_empty()`），并把 10 mm corner 控制用例也加入（基线探针已在 master 上证明其可检出）。

**N1（低，信息）— 检出/深度是采样依赖的，REPORT “必检出”措辞偏强**

- 实现：`deepest_penetration` 只对“相交三角形”的顶点+质心采样（`interference.rs:844-871`），再要求采样点严格在对方内部（`:965`）才判干涉。M3c 证明 1 mm 叠板一旦去掉质心样本就漏检。即 1 mm/50 mm“必检出”只对当前采样方案+当前几何成立，不是任意形体的严格判据。
- `REPORT.md:14` 的“因此…1 mm/50 mm 互穿必检出”建议改为“在本验收几何上必然检出”；模块文档与 REPORT §5-4 已提及采样常量，属如实披露范围，非阻塞。

**N2（低，信息）— 体积断言不检验估算器精度**

- `sample_intersection_volume`（`interference.rs:885-908`）是 16³ 分层采样；两个 duty 用例的 AABB 交集整体在双方内部，故 10,000/125,000 是**构造上精确**，不是估算器精度的证据（M3a 降为 1³ 仍绿）。REPORT §5-1、`volume_method` 字段均已如实标注“估算”，无夸大；仅提醒后续不要把这个数当成任意形状精确性证据。

**N3（信息）— 证据卫生：measured_values.txt 来自归一化前构建**

- `docs/evidence/waves/WP-D3/measured_values.txt:15` 出现 `volume=-0.000000`，是 `f64::sum` 空和归一化修复前的输出；最终代码 `interference.rs:1205-1210` 已归一化（我复跑为 `0.000000`）。证据内已注记，不影响判据；建议后续重生成该日志。

**N4（信息）— 改动面/依赖**

- 实际改动 = `interference.rs`（新）+ `mates.rs` + `lib.rs` + 新测试 + `Cargo.toml`/`Cargo.lock`（仅 `[dev-dependencies] serde_json`）+ 证据；`aether-contracts`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**` **零改动**（`git diff master...HEAD` 已核）。
- V3 §4.4 的 scope 只列了 `mates.rs`，但 Lead 任务书允许“aether-assembly 三文件 + 新测试 + 证据”；Cargo 两文件是 serde_json 测试依赖的最小机械产物（serde_json 已在 workspace/lock 中，无新增外部包），合理。
- 既有测试零改动：`git diff master...HEAD` 无既有测试文件；基线 28 条测试名在合并树 45 条中全部存在；无 `#[ignore]`/`should_panic` 新增；无容差放宽。

## ⑤ 未验证处（明确未验证，不猜测）

1. `--features occt` 后端路径：未构建/未跑；REPORT §5-3 已自认 not_covered。
2. 产品出口 / Gate-S 黑盒：MCP/HTTP/CLI 无装配干涉出口（REPORT §5-2 自认；`tools/gate_s/**` 未改，只有草案），未验证端到端。
3. `cargo test -p aether-kernel` 的 92 passed：未复跑（kernel 无 diff，风险低）；`aether-app` 只复跑了 chassis/phase6/capability 三个被引用的测试，未跑全量 app 套件。
4. 性能：合并树 `chassis_boundary_eval` 30.14 s，但证据里没有基线耗时；无法排除 `solve_mates` 内每对零件重建 BVH 造成的耗时回归（M03 无性能判据，REPORT 未声明性能）。
5. 非轴对齐/真实 CAD 装配的包含与薄互穿：只验证了盒体用例；旋转件、曲面件的采样依赖未评估。
6. 084826a 的原始日志：该 worktree 已不在，未复跑；已验证 `git diff --stat 084826a 20354e0 -- crates/aether-assembly` 为空，并在 20354e0 上重建探针复现红。

## 附：代码根因核对（对应交接模板“三件事”之一）

- **确为 BVH + 三角对求交（非 bbox 粗判）**：`TriBvh` 中位数分割、叶 4 三角形（`interference.rs:186-272`）；`collect_contacts` 按节点 AABB 剪枝、叶间逐三角对调用谓词（`:774-842`）；`tri_tri_intersect` 平面侧区间横穿 + 共面 2D 重叠（`:690-730`，`triangle_plane_segment :572-616`、`coplanar_2d_overlap :630-681`）。负例 frame+window（AABB 全嵌套、真实间隙 2 mm）静默，bbox 距离为 0 而报告给 2.0，证明面级。
- **体积**：1 mm 叠板真实相交体积 = 1×100×100 = **10,000 mm³**；50 mm 三轴 = 50³ = **125,000 mm³**，与实测一致；实现是 AABB 交集的 16³ 分层采样（`:885-908`），这两例因 AABB 交集整体在双方内部而**精确**，REPORT §5-1 如实说明“任意形状精确体积需布尔交、未交付”。
- **最小距离**：`mesh_min_distance_bvh` 分支定界（`:991-1051`）+ `tri_tri_distance`（顶点-三角形 6 组 + 边-边 9 组，相交即 0，`:733-759`），对称且与 bbox 距离无关；frame+window 用例 bbox 距离 0 → 实测 2.0。
- **根因命中**：旧判据 `seg_strictly_pierces_tri`/`tris_strictly_intersect`（master 版 `mates.rs`，本分支删除）只认“边严格穿过三角形内部”，对平行面/边界线接触全部沉默；`mates.rs:639-654` 新判据改为 `meshes_interfere`，1 mm/50 mm 由 0 → 1 的真实原因即此（基线探针 + M5 变异双向证明）。

---

# 复审（2026-12-06，B1/B2 修复后）— tip `9efed64` / master `67224f2`

## R0. 复审对象与 delta

- 新 tip `9efed64`：`f66944c`（B1/B2 修复）→ `a335c76`（证据）→ `0402643`（合并 master `67224f2`）→ `9efed64`（刷新日志）。master 已从首轮 `20354e0` 前进到 `67224f2`。
- 对当前 master 的净 delta 仍限于允许面：`interference.rs`、`mates.rs`、`lib.rs`、`tests/wp_d3_interference.rs`、`Cargo.toml`/`Cargo.lock`、证据；`git diff master...HEAD --name-status -- crates/aether-contracts docs/evidence/T15.0b_contract.md tools/ apps/ crates/aether-kernel crates/aether-app crates/aether-mcp crates/aether-lang` 为空；`mates.rs` 既有测试模块零改动（diff 无 `assert` 增删）。
- 方法同首轮：独立复跑 + 真跑破坏性变异（每次 `git checkout --` 还原，终态 `git status` 干净）+ 临时探针（用后删除）。**未提交、未改交付代码/测试。**
- 首轮 4 条注记的处置：N1 措辞已改（REPORT §1-1/§1-5/§5-4 改为“本验收几何上必检出”并披露采样依赖）；N3 `measured_values.txt` 已用修复后构建重生成；N2/N4 维持披露/无变化。

## R1. B1 复核（整件包含）— 真修，判定正确

- 代码：`evaluate_pair_bvh`（`interference.rs:992`）在 `contacts.pairs == 0` 时调用新增 `containment_metrics`（`:959`，AABB 包含 + `mesh_contained` 射线奇偶采样）；命中返回 `PairEvaluation{containment:true, triangles:0, penetration_depth_mm=包含余量, interference_volume_mm3=内件 mesh_volume()(散度定理), volume_method:"exact_inner_mesh_volume"}`（`:997-1011`）。`interference_report`（`:1245-1253`）对任何 `evaluate_pair_bvh` 命中的对把 `min_distance` 记为 0（材料重叠），并给 `InterferencePair` 序列化 `containment` 字段（`#[serde(default)]`，向后兼容）。`mates.rs` 改用同一 `evaluate_pair`：containment → 余量 depth，表面互穿 → 历史 bbox `min_pen`；旧 `containment_depth`/`mesh_fully_inside`/`ray_crosses_triangle`/`PARITY_RAY` 与不可达的包含体积分支已删除。
- 独立探针（tip 上临时测试，输出原文）：
  1. 真包含 `Outer=100³ ⊃ Inner=[25,75]³`：`pairs=1, containment=true, triangles=0, depth=25.000000, volume=125000.000000 (exact_inner_mesh_volume), min_distance=0, clashes=[("Outer","Inner",25.0)]` —— 与交付测试 `contained_body_is_reported_with_exact_volume` 一致，B1 泄漏消除。
  2. 旋转内件（30° 绕 z，仍在体内）：`containment=true, depth=36.339746（AABB 余量）, volume=8000` → 射线奇偶对旋转网格有效。
  3. 旋转外壳（45° 绕 z）+ 轴对齐内件：`containment=true, depth=40, volume=8000`。
  4. 大坐标（整体平移 1e5 mm）：`containment=true, depth=25, volume=125000` → 射线焊接容差（随 |t| 缩放）未导致误判。
  5. 假包含反例：①空心壳（外盒+反向内盒，内件在空腔）→ `pairs=[]、min_distance=15`；②L 形件（两相邻盒，内件在缺失角、在 L 的世界 AABB 内）→ `pairs=[]、min_distance=5`；③旋转外壳角部空区 → `pairs=[]、min_distance=27.78`；④既有 frame+window（AABB 全嵌套、2 mm 间隙）仍静默。**在覆盖的凹形/空腔/旋转/大坐标场景未发现假包含。**
- 破坏性验证（修复被测试钉住）：
  | # | 变异 | 结果 |
  |---|---|---|
  | R1 | 还原首轮前行为：`contacts.pairs==0 → None`（去掉包含探测） | lib **2 failed**（`containment_is_reported_with_the_exact_inner_volume`；既有 `mates::tests::test_containment_without_piercing_is_detected_as_clash`）+ 验收 **1 failed**（`contained_body_is_reported_with_exact_volume`，`tests:260`）；1 mm/50 mm/其余照常绿 → 修复同时被新旧测试钉住 |
  | R2 | `containment_metrics` 只留 `aabb_contains`、删 `mesh_contained`（仅 bbox 判包含） | 验收 **2 failed**：`aabb_overlapping_but_clear_bodies_are_not_interference`（`:323`，frame 内窗板被误报 containment，volume 31360）与 `min_distance_is_triangle_level_not_bbox_distance`（`:346`，min_distance 被置 0）→ “假包含”会被既有负例抓住，射线奇偶检查是必要的 |
  | R5 | 去掉“命中对 min_distance=0”覆盖，改回只用表面距离 | 验收 **1 failed**：`contained_body_is_reported_with_exact_volume`（`:285`，期望 0 得 25）→ 零间隙语义被钉住 |
- 结论：**B1 真修**；检测路径（表面相交优先，无相交才做包含探测）与 `mates.rs` 统一窄相均合理。

## R2. B2 复核（0.5 mm 负例）— 真补，负例有效（一处断言可收紧）

- 新验收 `gap_0p5mm_not_detected`（`tests:211`）：0.5 mm 间隙 → `pairs=[]、triangle_pairs=0、volume=0、min_distance=0.5、clashes=[]`；同测试 10 mm 角部正例控制 `pairs=1、depth=10`（`:242-247`，实测 volume=1000 见 measured_values）。
- 破坏性验证：
  | # | 变异 | 结果 |
  |---|---|---|
  | R3 | 死检测器（`evaluate_pair_bvh` 恒 `None`，模拟旧能力缺失） | `gap_0p5mm_not_detected` **FAILED at `:242`**（10 mm 正例控制 pairs 0≠1），同时 1 mm/50 mm/containment 红 → “0.5 mm 静默”不是空断言 |
  | R4 | 亚毫米阈值误放大（contacts=0 且表面距离<1 mm 时误报干涉） | **仅** `gap_0p5mm_not_detected` **FAILED at `:218`**（0.5 mm 被误报为 pair），其余绿 → 负例能抓住最相关的“阈值混淆”回归 |
- proven-red：在 master worktree（`cd3e41b`，detached）用交付的 `baseline_probe_m03.rs` 重建复跑：`gap_clashes=0（对但无信息）、overlap_x_1mm=0（应为 1）` → 判别式红、exit 101，与 `proven_red_baseline_probe_cd3e41b.txt` 一致；`git diff --stat cd3e41b 67224f2 -- crates/aether-assembly` 只有 WP-S9 的 `dfm.rs`（检测器逐字节同），基线等价成立。
- **小问题（非阻塞）**：`tests:225-228` 的 gap 断言为 `|gap-1e-6|<1e-6 || |gap-0.5|<1e-6`，第一支允许 `gap∈(0,2e-6)`——把 0.5 mm 报成“近零/接触”也能通过第一支；建议收紧为 `|gap-0.5|<1e-6`，正例控制可加 `volume≈1000` 断言（REPORT 写了 1000 但测试只断言 depth）。

## R3. 复跑结果（tip `9efed64`，独立执行）

| 项 | 实测 |
|---|---|
| `cargo test -j 1 -p aether-assembly --test wp_d3_interference` | **10 passed / 0 failed**（含首轮 8 条 + B1/B2 两条；1 mm/50 mm/min_distance/反 bbox 仍绿） |
| `cargo test -j 1 -p aether-assembly` | **39 passed（lib）+ 10 passed（验收）+ 0**，0 failed |
| `cargo test -j 1 -p aether-kernel` | **92 passed / 0 failed / 24 个 result 二进制** |
| `aether-app`：chassis / phase6 / capability | **1 / 8 / 1 passed**（chassis 31.07 s，与首轮 30.14 s 同量级） |
| `cargo fmt --all -- --check` / `clippy -p aether-assembly --all-targets -D warnings` | exit 0 / exit 0 |
| 基线 | `cd3e41b` 上交付探针重建复跑：判别式红、exit 101（同交付日志） |
| 首轮三条判据 | 1 mm（36 对/depth 1/vol 10000）、50 mm（18/50/125000）、min_distance 2.0 均保持绿 |

## R4. 非阻塞问题（0 阻塞）

1. **证据文件过期**：`docs/evidence/waves/WP-D3/acceptance_tests_green.txt` 仍是首轮 `running 8 tests` 的旧日志，而 `REPORT.md:32/38` 用它作 10 条验收的依据；实际复跑 10/10 绿、`assembly_suite_green_merged.txt` 亦为 10。建议重生成该日志（证据卫生，不影响代码）。
2. **0.5 mm gap 断言 OR 支偏宽**：见 R2 末（`tests:225-228`）。
3. **“包含且表面贴合”走表面互穿分支**：内件完全在壳体内但与外表面共面/相切时，`contacts.pairs>0` 使包含探测不触发 → `containment=false`、depth 为采样深度；探针：外壳 100³、内件 [20,80]²×[0,50]（底面贴壳底）→ `pairs=1、containment=false、triangles=12、depth=20、volume=180000（=内件体积，数值正确）、clashes depth=50`；而旧 `containment_depth` 会给余量 0。REPORT §1-3/§4 “整件包含用包含余量（与旧 containment_depth 同值）”只对**非贴合**包含严格成立；建议文档注明或补一条贴合包含测试。无既有测试回归（28 基线全绿、既有包含单测 40 mm 绿、chassis 0 clash）。
4. **残余采样/奇偶风险（未证明穷尽）**：`mesh_contained` 是采样判定（每实体 ≤4096 三角形 stride，顶点+质心；固定方向射线奇偶 + t 焊接），超大/病态网格（射线擦边、超大坐标薄特征）理论上仍可能误判；本轮实测覆盖盒体/凹形/空腔/旋转/1e5 mm 场景，未发现假包含。

## R5. 最终判定

**可信（0 阻塞）。** B1 已从“结构化报告漏报纯包含、`exact_inner_mesh_volume` 不可达”改为“无表面相交时包含探测 + 精确内件体积 + `min_distance=0`”，并被 R1/R2/R5 三个方向的变异和独立探针验证钉住；B2 的 0.5 mm 负例带正例控制，R3/R4 证明其对“死检测器”和“宽松阈值”两类回归都有判别力，master 判别式红也在 `cd3e41b` 独立复现。首轮 N1/N3 已按承诺处置。剩余 4 条均为非阻塞（1 条证据文件重生成、1 条断言收紧、1 条贴合包含语义注释、1 条残余采样风险披露），不影响合并；建议合并前顺手处理第 1/2 条。
