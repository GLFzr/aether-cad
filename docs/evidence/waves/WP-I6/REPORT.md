# WP-I6 报告

**标准件/型材库（register M25，档 2）** — 分支 `task/WP-I6`，基线 master `92d26d4`。
`fixed = 1`（M25 的「无 RHS 型材」项） / `resolved = 1`（M25 条目本身） / `not_covered = 2`（M25 的「轴承仅包络」项与「无焊缝/结构分析」项）。

M25 原文（`docs/evidence/plan_audit/register.json`）：「标准件/型材库不足（无 RHS 型材；轴承仅包络；无焊缝/结构分析）」——**三项缺口**。本 WP 只关闭第一项（RHS/SHS/CHS 型材已落地）；轴承仍**只到包络**、且**没有**焊缝模型与结构分析，这两项原样保留为缺口并计入 `not_covered`，不得被读成「M25 已全部关闭」。

## 1. 做了什么（逐条对应 §4 的动作编号）

1. **新建 crate `crates/aether-standards`（+ 根 `Cargo.toml` workspace member）。**
   库不是 50 个写死的模型：每个「族」只有一个参数化生成器（`src/generators.rs`），库本体是
   `data/standards.json` 里的**尺寸系列**。当前交付 **63 件**标准件，分四类十族：
   - 紧固件（36）：ISO 4762 内六角圆柱头螺钉 15 件（M3–M12）、ISO 4017 六角头螺栓 5 件、
     ISO 4032 六角螺母 8 件、ISO 7089 平垫圈 8 件；
   - 型材（14）：RHS 方矩管 6 件、SHS 方管 4 件、CHS 圆管 4 件；
   - 轴承（6）：6001/6002/6003/6004/6005/6205 深沟球轴承**包络**（内圈孔＋外径之间的环体；滚道与滚动体不建模——M25 原文即把「轴承仅包络」列为**缺口**，本 WP 未关闭该项，见 §5-3）；
   - 连接件（7）：等边角码 3 件、方形连接板/法兰板 4 件（中孔 + 四角安装孔）。

2. **一份形状定义，两条消费者（`src/recipe.rs`）。** 每个族生成器返回有序的 `Op` 列表
   （`Extrude` / `Cylinder` / `Union` / `Subtract`）。同一份 recipe 有两个出口，因此两条通道不可能漂移：
   - `PartRecipe::execute(&dyn GeometryKernelTrait)` 直接走**内核 API**（`extrude_polygon`、
     `create_cylinder`、`boolean_op` 精确布尔）→ 真 B-Rep，非降级、非包围盒；
   - `PartRecipe::emit_dsl` 写出等价的 `.aether` `sketch`/`let` 管线 → 同一件活体可被普通
     `part("...", solid = <let>)` 引用。
   `standard_part_volumes_match_closed_form` 逐件把体积对上手算闭式（63/63，最差偏差
   4.0e-15 相对），这是「真几何」而不是包围盒的独立证据（M8x30 螺钉若用包围盒会偏 **+162.6%**：真实包围盒 13×13×38 = 6,422 mm³，实体 2,445.115 mm³）。

3. **查询 API（`src/catalog.rs`，`src/error.rs`）**：按类目（`by_category`）、按族
   （`by_family`）、按族+规格（`find`）、按件号（`find_id`）、子串检索（`search`）；
   非法规格**全部 Err** 且错误里点名「存在哪些族/哪些规格」：`UnknownFamily` / `UnknownSize` /
   `UnknownCategory` / `MissingParameter` / `InvalidParameter` / `InconsistentSize`。
   `Catalog::load()` 对每一行都实际生成一次 recipe，**装载即校验**（坏行进不了目录）。

4. **端到端装配用例（`src/assembly_spec.rs` + `tests/wp_i6_assembly.rs`）。**
   `assembly_module_source` 把「放置好的目录件 + mate」生成一份完整 `.aether` 装配模型
   （`part(...)` + `mate(...)`），由 **WP-D2 的 `build_assembly`** 装配、**WP-S11 的精确 STEP
   写出**导出。用例是「螺栓压板节点」：CHS42.4x3.2 圆管 + CP80x80x8 连接板 + ISO4762-M8x30 螺钉
   + ISO4032-M8 螺母 + ISO7089-M8 垫圈，6 条 mate（offset×3 / parallel×2 / coincident×1），
   面间留 0.1–0.2 mm 间隙、各配合孔留间隙，故「每件一 solid」由几何本身保证。另有
   `standard_parts_all_assemblable_in_one_assembly` 把**全部 63 件**放进同一份装配模块过一遍
   WP-D2 入口，直接对齐「≥50 件可装配」的字面要求。

5. **Gate-S 用例草案 + case_change_record（不改 `tools/gate_s/**`）。**
   `gate_s_case_draft.json` 4 条（M×2 / S×1 / R×1），`case_change_record.json` 记录新增断言与
   `register_accounting`，并给出 instrumentation 请求（driver 缺 `standards` op，属 Gate-S owner）。

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|------|--------|------|------|
| 1 | `standard_parts_catalog_50` 绿：≥50 件，逐件可生成、体积>0、可导出，列出清单 | **63 件**，四类十族齐全；63/63 体积>0 且 watertight；63/63 表示为非降级精确 B-Rep；63/63 STEP 至少 1 个 `MANIFOLD_SOLID_BREP`；63/63 经 `part(...)` 引用后体积与直接生成一致（≤1e-9 相对） | `cargo test -j 1 -p aether-standards --test wp_i6_catalog -- --nocapture` → `test result: ok. 3 passed; 0 failed`（1.9 s） | 通过 |
| 1b | 体积必须来自真几何（非包围盒） | 63/63 与手算闭式一致，最差偏差 **4.012e-15** 相对（限 1e-9） | 同上（`standard_part_volumes_match_closed_form`） | 通过 |
| 1c | 「≥50 件**可装配**」的字面检查：整库一次性装进同一份装配模块 | **63/63 件**同处一份 `.aether` 装配（63 个 `part(...)`），由 WP-D2 装配入口全部解析成功（每件都过 `validate_step_exportable_solid`），63 行 BOM，总质量 14.945905 kg | `cargo test -j 1 -p aether-standards --test wp_i6_catalog -- --nocapture`（`standard_parts_all_assemblable_in_one_assembly`） | 通过 |
| 1d | **判据口径**：`standard_parts_catalog_50` 是**阈值**判据（`catalog.len() >= 50`），Rust 见证**不把件数钉到 63**（62 件仍绿、49 件才红）；把交付件数钉死的职责在 Gate-S 草案：`WP-I6-standard-parts-catalog-50` 用 `family_size_counts_exact`（十族逐个精确件数）+ `category_counts_min` 钉，缩减系列必须走一次记录在案的语料变更 | `grep -n "catalog.len() >= 50" crates/aether-standards/tests/wp_i6_catalog.rs`（断言原文）；63 是本 WP 的实测交付值 | 说明 |
| 2 | `standard_part_assembly_end_to_end` 绿：≥3 标准件装配 + BOM + STEP 每件一 solid | **5 件**标准件；BOM **5 行**（件号/数量/材料/单件体积/单件质量/行质量）；**6 条 mate 全部 satisfied**；总质量 **0.715963 kg**；STEP **5 个 MANIFOLD_SOLID_BREP / 5 个 CLOSED_SHELL**，非降级 | `cargo test -j 1 -p aether-standards --test wp_i6_assembly -- --nocapture` → `test result: ok. 2 passed; 0 failed`（0.41 s） | 通过 |
| 3 | 两条都有 proven-red（基线 master 上红） | master `92d26d4` 上无 `crates/aether-standards`（`git show master:...` → path does not exist；`cargo test -p aether-standards` → exit 101）；test-only commit `4dfcaa3` 上两条用例 compile-red（2 个 `E0432`），exit 101 | 见 §3 与 `proven_red.json`、`proven_red_baseline*.log` | 通过 |
| 4 | `cargo test -j 1 -p aether-standards` 全绿 | `4 passed`(单元) + `3 passed`(catalog) + `2 passed`(assembly) + `1 passed`(doctest) = **10 passed / 0 failed** | `cargo test -j 1 -p aether-standards` | 通过 |
| 4b | `cargo test -j 1 -p aether-assembly` 全绿，既有测试一个不少 | **66 passed / 0 failed**（lib 42 + wp_d2_assembly 13 + wp_d3_interference 11 + 0 doc）；`git diff master -- crates/aether-assembly` 为空（未触碰） | `cargo test -j 1 -p aether-assembly` | 通过 |

**交付清单（63 件，括号内为内核实测体积 mm³）**

- 内六角螺钉 ISO 4762（15）：M3x8(120.787) M3x12(149.061) M4x10(264.013) M4x16(339.412)
  M5x12(484.704) M5x20(641.783) M6x16(858.676) M6x25(1113.145) M8x20(1942.460) M8x30(2445.115)
  M8x40(2947.770) M10x30(4089.686) M10x40(4875.084) M12x40(7057.906) M12x50(8188.880)
- 六角头螺栓 ISO 4017（5）：M6x20(911.897) M8x30(2283.663) M10x40(4560.489) M12x50(7759.309) M16x60(17052.022)
- 六角螺母 ISO 4032（8）：M3(50.617) M4(106.739) M5(193.825) M6(344.107) M8(715.270) M10(1319.660) M12(1988.794) M16(4596.324)
- 平垫圈 ISO 7089（8）：M3(15.221) M4(39.276) M5(56.478) M6(129.484) M8(233.031) M10(455.138) M12(799.143) M16(1439.635)
- RHS 方矩管（6）：RHS40x40x3(44400.000) RHS50x50x3(56400.000) RHS60x40x3(67680.000) RHS80x40x4(134400.000) RHS100x50x4(227200.000) RHS120x60x5(425000.000)
- SHS 方管（4）：SHS25x25x2(18400.000) SHS30x30x3(32400.000) SHS40x40x3(53280.000) SHS50x50x4(110400.000)
- CHS 圆管（4）：CHS33.7x3.2(30661.944) CHS42.4x3.2(39408.138) CHS48.3x3.2(54407.358) CHS60.3x3.6(96189.284)
- 轴承包络（6）：BEARING-6001(4021.239) 6002(5647.798) 6003(7351.327) 6004(12855.397) 6005(14928.848) 6205(24492.642)
- 角码（3）：ANGLE-L30x30x3-60(10260.000) ANGLE-L40x40x4-80(24320.000) ANGLE-L50x50x5-100(47500.000)
- 连接板/法兰板（4）：CP60x60x6(20539.712) CP80x80x8(48403.983) CP100x100x8(75897.080) CP120x120x10(136923.563)

完整逐件日志：`docs/evidence/waves/WP-I6/criteria_catalog_green.log`。

## 3. proven-red

- 基线：`master` = `92d26d425dace4bda708b3c5fe1b4b8526532863`。基线探针：`git show master:crates/aether-standards`
  → `fatal: path 'crates/aether-standards' does not exist in 'master'`；`cargo test -j 1 -p aether-standards`
  → `error: package ID specification 'aether-standards' did not match any packages`，**exit 101**
  （日志 `proven_red_baseline_master_probe.log`）。
- test-only commit：`4dfcaa3070b71ae288084accb751e1f7feee7445`
  「test(wp-i6): failing standard-parts catalog + assembly witnesses (M25)」——该 commit 只带
  crate manifest + 两条用例 + 占位 `src/lib.rs`。
- 红：`cargo test -j 1 -p aether-standards` → **exit 101**，
  `error[E0432]: unresolved imports 'aether_standards::Catalog', 'aether_standards::Category',
  'aether_standards::StandardPart'`（`wp_i6_catalog.rs`）与
  `aether_standards::assembly_module_source / StandardMateSpec / StandardPartInstance`
  （`wp_i6_assembly.rs`）；`error: could not compile 'aether-standards'`。
  日志 `proven_red_baseline.log`。
- 绿：修复 commit `3680d98868eb63fc84dc13184c548a68ab8f29b7`；收尾 `git merge master`（master
  `79b76c8a7c0f6917f533080296e1dd36e3e7efad`，含 WP-K5 / WP-I1）→ merge commit
  `e429871d8338e57d98922c8bb04615a7c02a5a77`，无冲突；**合并后**两条用例仍分别
  `test result: ok. 3 passed; 0 failed`（catalog）/ `ok. 2 passed; 0 failed`（assembly），
  日志 `criteria_catalog_green.log` / `criteria_assembly_green.log`。
- 另：对**合并后的 master** `79b76c8` 重跑了缺能力探针（`git show 79b76c8:crates/aether-standards`
  → path does not exist；`cargo test -p aether-standards` → exit 101），所以 proven-red 不只成立于
  分支基点 `92d26d4`。日志 `proven_red_baseline_master_probe.log`。

## 4. 影响面

- **新增（不触碰任何既有实现）**：
  - `crates/aether-standards/**`（新 crate：`Cargo.toml`、`data/standards.json`、`src/{lib,error,recipe,generators,catalog,assembly_spec}.rs`、`tests/{wp_i6_catalog,wp_i6_assembly}.rs`）；
  - 根 `Cargo.toml`：workspace members 加 1 行（`crates/aether-standards`）；
  - `Cargo.lock`：新增一个 workspace 包导致的机械变更（无新增第三方依赖：只用到 workspace 已有的
    `serde` / `serde_json`，dev-dependency 用 workspace 内的 `aether-kernel` / `aether-lang` / `aether-assembly`）；
  - `docs/evidence/waves/WP-I6/**`（本报告、proven_red.json、Gate-S 草案、case_change_record、全部日志与 `test_name_ledger.txt`）。
- **未改动**：`crates/aether-assembly/**`（`git diff master --` 为空）、`crates/aether-lang/**`、
  `crates/aether-kernel/**`、`apps/**`、`tools/gate_s/**`（`git diff master -- tools/gate_s` 为空）。
- **既有测试 / 断言 / 容差**：**零改动、零删除、零 skip**。新增测试 10 个（4 单元 + 5 集成 + 1 doctest），
  见 `test_name_ledger.txt`。
- **契约**：未触碰 `crates/aether-contracts/**` 与任何契约文档（`T15.0b_contract.md` 未改）。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **Gate-S 无法自动驱动本能力（需要 Gate-S owner 决策）。** 库是 Rust crate，不是 HTTP/MCP 面；
   `tools/gate_s/driver.py` 没有 `standards` op，WP-I6 又无权改 `tools/gate_s/**`。四条草案已按
   WP-D2 的先例标 `instrumentation_status = pending_gate_owner_standards_op` 并写清所需 op/断言；
   在插桩前它们**不得**计入任何 PASS/REFUSED 比例。另：WP-D2 记录的 `assembly` op 缺口同样适用于本 WP 的装配用例。
2. **螺纹未建模（明确声明，非隐瞒）**：螺钉杆为公称大径，螺母孔为**粗牙攻丝底孔**（≈0.85 d，M8 即 6.8 mm；这是攻丝前的钻孔直径，**不是**螺纹小径）；螺纹真几何属 WP-I8。
   因此装配用例里螺母与螺钉是「同轴分离放置」（刚性无 DOF 求解器，WP-D2 只测量不解算）。
3. **M25 未关闭的两项（`not_covered = 2`）**：
   - **轴承仅包络**：M25 原文就把「轴承仅包络」列为缺口，本 WP 仍是包络（内孔到外径一环，无滚道/滚动体），因此该项**保持为缺口**，不得写成「M25 要求包络、已实现」；
   - **无焊缝/结构分析**：本 crate 不提供焊缝几何、焊件组合或结构分析能力，该项**未被触碰**。
   另：型材为方角包络（EN 10219 的外圆角与壁厚公差未建模），若后续要求「可下料/可制造」需补外圆角与负公差；
   这些措辞在 WP-X2 重写能力声明时必须保持「已做 RHS/SHS/CHS 型材；轴承仅包络；无焊缝/结构分析」。
4. **`Cargo.lock` 变更**：新增 workspace 成员的必要机械改动，无新增外部依赖；如果 Lead 的合并流程
   对 `Cargo.lock` 有额外要求，请复核该 hunk。
5. **审查轮次**：第 1 轮 Lead（reviewer）结论「有条件可信：1 阻塞（M25 记账 overclaim）+ 3 处数据标签」，
  全部按 §1/§5-3 所列改法处理（记账 1/1/2、轴承/焊缝措辞、攻丝底孔、EN 10056-1、+162.6%、阈值判据说明），
  记录见 `proven_red.json.review_rounds` 与 `REVIEW.md`。
6. **数据标签口径**（本轮审查订正）：螺母孔按**粗牙攻丝底孔**（≈0.85 d）建模，不称「公称小径」；角码族的 `standard` 字段标为 **EN 10056-1 等边角钢截面、按长度切料（参考尺寸，非标准件号）**，不再误引 `DIN 7976`（那是六角头自攻螺钉标准）；包围盒高估比例订正为 **+162.6%**。
7. **未跑全 workspace 的测试套件**（按 WP 要求只跑 `-p aether-standards` / `-p aether-assembly`，
   分别 10 / 66 passed，均为**合并 master 之后**在 `e429871` 上复跑）；额外的回归门是
   `cargo check -j 1 --workspace`（exit 0，证明新增 workspace member 未破坏任何其他 crate 的编译）与
   `cargo fmt -p aether-standards -- --check`（exit 0），日志见本目录（均为合并后复跑）。
