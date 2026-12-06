# WP-D3 独立审查报告（REVIEW）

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
