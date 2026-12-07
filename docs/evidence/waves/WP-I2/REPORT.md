# WP-I2 报告 — 公差 / GD&T / PMI（M09 / R56，档 2）

- 分支 `task/WP-I2`；基线 master **`60db96a`**（创建 worktree 时的 master = WP-D4 最新）。
- 代码+测试提交：`4c7ff73`（aether-lang 公差模型 + PMI 映射）、`8bf1529`（DFM 公差 + 最坏情况叠加 + 检验表）、`516fc98`（AP242 PMI 注入 + 图纸公差文本）、`e4d5696`（MCP 集成：DFM/PMI/图纸/检验表产品面）；独立审查后修复：`c9776dc`（B1：PMI 实体 id 一次分配 + 实体图闭合/回读测试 + 产品证据重采）、`8c2c235`（B2：入库 proven-red 基线 raw 日志）。
- 合入 master 链：`aaf2bcf`（`2ac9913`）、`5841352`（`3f04762`）、`26bde6c`（`2a16617`）、`167f7b1`（审查修复前的 master 快照，含 WP-K8）、**`95bfa6c`（merge commit `8ec0472`，含 WP-K9 全局容差体系等；无冲突）**、**`1550024`（merge commit `be91d23`；master 已含 Lead 对我方 `8ec0472` 的合并 + WP-I9/K11 修复；无冲突）**、**`9d95428`（merge commit `4918ffa`；含独立审查第二轮复审「可信（阻塞项 0）」+ WP-K8/K11 follow-up；无冲突）**。最终验收在 `9d95428` 合并树上重跑（3-crate 57 块/333 passed；5-crate **92 块/623 passed**，均 0 failed）。第二轮复审见 `REVIEW.md` §6/§7（B1–B5 全部落实，结论「可信」）。
- 私有构建目标 `G:/newcad/target/WP-I2`（proven-red 基线树 `G:/newcad/target/WP-I2-red`）；cargo 一律 `-j 1`、`RUST_TEST_THREADS=1`。
- 证据目录 `docs/evidence/waves/WP-I2/`：`REPORT.md`、`REVIEW.md`、`proven_red.json`、两条基线探针源码 + **已入库的 raw 基线日志**、`gate_s_case_draft.json`、`acceptance_*.txt`/`wp_i2_postmerge.log`、`product_*` 产品证据、`regenerate_product_evidence.py`（可复跑）；Gate-S 变更记录 `docs/evidence/gate_s/case_change_records/WP-I2.json`。
- **raw 日志入库说明（review B2）**：本包所有 `.log` 证据都已 tracked（`git ls-files docs/evidence/waves/WP-I2/*.log` 可核对），内容为当次命令的原始输出，含命令/HEAD/退出码表头。入库时仓库旧 `.gitignore:18` 的 `*.log` 规则会忽略它们，故用 `git add -f` 强制加入；之后 master（WP-K9）已把 `!docs/evidence/**/*.log` 加进 `.gitignore`，规则不再阻碍这些文件。

**报数（V3 §1 口径）**：**`fixed = 1 / 1`**（register M09 的「无公差/GD&T 模型 + AP242 PMI」能力真做出：公差进入模型快照并参与 DFM / 最坏情况间隙 / 图纸 / 检验表，且 AP242 STEP 带可数、可读回、实体图闭合、与参数对应的 PMI 实体；M09 的 why 里点名的「AP242 PMI 数据链路、公差传播、检验表」三条中，数据链路与检验表已交付）；**`resolved = 0`**（M 类能力缺失，没有用「显式拒绝」消解任何一条）；**`not_covered = 2`**：① R56 的「装配」子项——最坏情况间隙是显式 API/DFM 可选参数，未与装配 `mate()`/约束求解器自动联动；② M09 的 why 点名的「公差传播」——布尔/特征链上的公差传播与全局容差（R24 / WP-K9 域）未交付，`ToleranceModel` 只是声明级快照。其余 §5 列出的限制属本 WP scope 外或档 3 条目，不按 register 条目计（另见 §5 的 GD&T 校验边界与角度公差披露）。

## 1. 做了什么（逐条对应 WP-I2 动作 1–4）

### 1.1 公差语义一等公民（动作 1）

| 消费者 | 落地 | 证据（测试） |
|---|---|---|
| **模型快照**（名义值/上下偏差） | `aether-lang/src/tolerance.rs` 新增 `ToleranceModel` / `ParameterTolerance`：每个带公差的 `@param` 一行，含 `nominal`、**有符号** `upper_deviation` / `lower_deviation`、参数单位、声明形式（`±` 对称 / 显式单边）、物理量类别（Linear/Angular）、源 span；同时提供 `nominal_mm()/upper_deviation_mm()/lower_deviation_mm()/format_deviations()` 四个消费者共用口径。**无公差的参数不产生行**（不是零宽带）。 | `cargo test -p aether-lang --lib tolerance`：13 条（对称/单边/单位换算/非有限拒绝/上<下拒绝/缺半带拒绝/角度/空模型/PMI 映射等） |
| **DFM**（窄公差提示高精度/成本） | `aether-assembly/src/dfm.rs` 新增文档化的 `ToleranceCapability`（Cnc3Axis：band < 0.1 mm → WARNING、< 0.02 mm → ERROR；注塑：0.2 / 0.05）与 `DfmAuditor::audit_tolerance_feasibility`、`audit_part_with_tolerances`（几何规则 + 公差规则合并；工具构造体照旧显式拒绝）。`±0.001` 的孔 → `DFM-TOL-002` ERROR「needs grinding/EDM/honing and 100 % inspection」，消息含参数名、band、工艺能力；`±0.2` 无限窄报警。 | `tolerance_participates_in_dfm`（MCP 产品面）+ `aether-assembly/tests/wp_i2_tolerance.rs` |
| **间隙/干涉**（最坏情况公差叠加） | `aether-assembly/src/tolerance.rs` `worst_case_clearance(nominal, model, contributions)`：算术 worst-case（所有贡献同时取最坏极限；**明确不是 RSS 统计**），返回 min/max gap、band、`interference_possible`、逐贡献极值；贡献必须指向模型中**带公差**的线性参数（没声明公差 ≠ 精确，拒绝而不是当 0）。DFM 工具可选参数 `worst_case_clearance` 直接消费同一快照。 | `worst_case_clearance_catches_tolerance_interference`（assembly）+ `worst_case_clearance_is_answered_from_the_tolerance_snapshot`（MCP） |
| **图纸**（DXF TEXT/DIMENSION 可见；**通道限定**） | `aether-kernel/src/hlr_drafting.rs`：`DimensionTolerance`（校验 finite / upper >= lower）+ `DimensionSeed::tolerance` + `parameter_with_tolerance()`；DXF 尺寸文本写成 `90 %%p0.02`（DXF R2000 的 `%%p` 正负号控制码）或 `40 +0.05/0`，SVG 写 Unicode `90 ±0.02`；`DimensionMatchReport` 同时暴露 `tolerance`。无公差尺寸仍是裸名义值。**当前只有 MCP `aether_export_manufacturing_bundle` 的 `bundle.drawing_dxf` 通道带公差**；HTTP `POST /api/export/drawing_dxf` 仍走 `aether-app/src/server.rs` 的无公差 `DimensionSeed::parameter`（不在本 WP write scope，见 §5-2）。 | `drawing_dimension_carries_tolerance`（kernel）+ `bundle_drawing_carries_tolerance`（MCP bundle 的 `drawing_dxf`） |
| **检验表** | `aether-assembly/src/tolerance.rs` `inspection_plan(&model)`：每行 参数 / 名义 / 单位 / 上偏差 / 下偏差 / band 文本 / 上下极限 / mm 值 / **检验方法 + 依据 + 成本等级**（band >=0.2 钢尺卡尺；0.05–0.2 游标卡尺；0.01–0.05 千分尺/内径量表；<0.01 CMM/气动量仪 100% 检；角度 → 角度仪/CMM）。经 MCP `aether_inspect_ast_and_params` 的 `inspection_plan` 字段输出。 | `inspection_plan_lists_nominal_and_method_per_parameter`（assembly）+ `inspection_plan_is_exposed_by_the_model_snapshot`（MCP） |

解析层配套：`ParamDecl` 记录公差字面量的**单位**（`+-0.02in` 不再被当参数单位数值）与声明形式；`@param(... upper_tol = 0.021mm, lower_tol = 0.0mm)` 支持单边/尺寸代号式带；`@param` 与裸 `param` 两种声明形式都捕获公差。

### 1.2 AP242 PMI（动作 2）

- `aether-kernel/src/step_io.rs` 新增 `attach_ap242_pmi(stp, annotations)`：把模型公差/GD&T 映射出的 PMI 实体追加到**已经序列化的 AP242** STEP（两个后端共用：`GeometryKernelTrait::write_step` 没有 PMI 通道，contract D16 #19；导出层是唯一同时知道模型公差与 STEP 文本的地方）。写出的实体与本仓既有 `StepPart21Writer`/`StepParser` 的 AETHER PMI profile 一致：
  - `DIMENSIONAL_SIZE_WITH_PATH('bore_d','plus_minus_bounds:24.0/0.021/-0.021',#anchor)`（每个带公差的长度参数一条，名字=参数名）；
  - `GEOMETRIC_TOLERANCE('FLATNESS','FLATNESS|datums:A',#measure,#anchor)`（`@geometric_tolerance(kind=..., zone=..., datum=...)`）；
  - `DATUM_FEATURE('A',#anchor,.T.)`（`@datum(letter=...)`）。
- 新增 `census_step_pmi(stp) -> StepPmiCensus`（按实体定义计数，不是字符串猜测）与 MCP 导出 payload 的 `pmi` 字段（entity_count / 三类计数 / entities 名字 / interpreted / ignored tags）。
- **诚实边界**：非空 annotations 才注入；非 AP242 payload → `Err`（不往 AP214 里写它不支持的实体）；找不到 shape representation/solid 锚点 → `Err`（不写悬空引用）；这是**可识别的 PMI 子集**（实体名 + 数值可读回），不是完整 AP242 tolerance-zone 语义图（见 §5-1）。

### 1.3 无公差/非法公差的处置（动作 3）

- `ToleranceModel::from_module`：仅 `@param`/`param` 带公差时出行；**无公差 → 0 行、0 PMI、0 检验行、0 DFM 公差发现**（全部有测试钉住）。
- 非法公差 → `Err`（不是静默丢弃）：非有限（400 位 `+-` 字面量溢出为 inf）、上偏差 < 下偏差（`upper_tol=0.01, lower_tol=0.02`）、只声明半带、公差单位与参数单位物理量不一致（mm 参数 `+-0.02deg`）、非长度/角度参数上的公差。MCP `aether_apply_code_patch` 在求值前校验 → JSON-RPC error；`DimensionTolerance::new` 同样拒绝画图前的非法带。

### 1.4 Gate-S 用例草案 + case_change_record（动作 4，未改 `tools/gate_s/**`）

- `docs/evidence/waves/WP-I2/gate_s_case_draft.json`：
  - **修改** `C-AUDIT-M09-pmi-fast`：原用例用「plain box」期望 `GEOMETRIC_TOLERANCE` ≥1，与任务动作 3「无公差 → 无 PMI」直接矛盾；改为 tolerance/GD&T 模型（`bore_d = 24.0mm +-0.021mm` + `@datum` + `@geometric_tolerance`），断言收紧为三条精确实体子串（`DIMENSIONAL_SIZE_WITH_PATH('bore_d'`、`GEOMETRIC_TOLERANCE('FLATNESS'`、`DATUM_FEATURE('A'`）——要求实体与参数/GD&T 对应，而不只是「存在」。
  - **新增** `C-AUDIT-M09-dfm-tol-fast`：plain box + 一个 `±0.001` 参数 → 期望 `violation_count == 1`（恰好是 DFM-TOL-002；box 无几何 DFM 发现）。
- `docs/evidence/gate_s/case_change_records/WP-I2.json`：记录原/新断言、依据（动作 3）、基线红结论；声明无放宽容差、无新断言类型、仅提案不落地（待 Lead/gate owner 应用）。

## 2. 完成判据自检（合并 master 后、合并树上实测）

| 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|
| `tolerance_participates_in_dfm` 绿 | `±0.001` → 1 条 `DFM-TOL-002` ERROR（点名 `bore_d` + `±0.001` + grinding/EDM）；`±0.2` → 0 条；无公差 → 0 条且 `tolerance_count=0`；plain box + 一个窄带 → `violation_count=1`（与 Gate-S 草案一致）；`worst_case_clearance` 返回 min −0.025 / max +0.045 mm、`interference_possible=true` | `cargo test -j 1 -p aether-mcp --test wp_i2_tolerance_pmi tolerance_participates_in_dfm` / `... worst_case_clearance_is_answered_from_the_tolerance_snapshot` | **通过** |
| `step_pmi_entities_count` 绿 | 带 `±0.021` + `@datum` + `@geometric_tolerance` 的模型：AP242 文件 3 个 PMI 实体（1 DATUM_FEATURE + 1 GEOMETRIC_TOLERANCE + 1 DIMENSIONAL_SIZE_WITH_PATH），`StepPart21Parser` 读回 `bore_d` 名义 24.0 / 上 +0.021 / 下 −0.021；无公差模型 → 0 实体；AP214 payload → `Err` | `cargo test -j 1 -p aether-mcp --test wp_i2_tolerance_pmi step_pmi_entities_count` / `cargo test -j 1 -p aether-kernel --test wp_i2_tolerance_pmi` | **通过** |
| `drawing_dimension_carries_tolerance` 绿 | DXF 尺寸文本 `90 %%p0.02`（对称）、`40 +0.05/0`（单边）；SVG `90 ±0.02`；无公差尺寸为裸 `120`，且 `dimension_report` 无 band | `cargo test -j 1 -p aether-kernel --test wp_i2_tolerance_pmi drawing_dimension_carries_tolerance` | **通过** |
| 三条都有 proven-red（基线 master 红） | 基线 `60db96a`：DFM payload 无 tolerance 字段（0 findings）；AP242 文件 15,723 B / 0 PMI 实体；DXF 11,853 B / 0 公差标记。三条探针 exit 101 | 见 §3 与 `proven_red.json` | **通过** |
| `cargo test -j 1 -p aether-lang -p aether-mcp -p aether-kernel` 全绿；既有测试一个不少 | 原判据命令在最终 `master 9d95428` 合并树（`4918ffa`）实测：**57 个测试结果块 / 333 passed / 0 failed / 0 ignored / exit 0**（`acceptance_required_3crate_final.txt`）。**另做 5-crate 全量实测**（`wp_i2_postmerge.log`，5-crate 联合命令 `-p aether-lang -p aether-mcp -p aether-kernel -p aether-assembly -p aether-app -- --test-threads=1`，`--no-fail-fast` 语义由 cargo 顺序执行）：最终 `master 9d95428` 合并树 **92 个测试结果块 / 623 passed / 0 failed / 0 ignored / exit 0**（该 raw 日志已入库，见头部说明）。其中本 WP 全部新测试（`wp_i2_tolerance_pmi`、`pmi_entity_graph_is_closed_and_typed`、`geometric_tolerance_zone_roundtrips` 等）与历史 pre-existing 回归（`wp_s4_invariants::chamfer_volume_change_sign_is_correct`、`wp_s10_mcp_decompile::mcp_decompile_reports_lossy`）均为 `ok`。历史 log `acceptance_required_suite_final.txt` / `acceptance_required_suite_wp_k11_merged.txt` 留档追溯；`git diff 60db96a..HEAD -- crates` 中 `#[test]`/`#[ignore]` 删除数 = **0**。 | `cargo test -j 1 -p aether-lang -p aether-mcp -p aether-kernel -p aether-assembly -p aether-app -- --test-threads=1`（exit 0） | **通过** |
| `-p aether-assembly -p aether-app` 无回归（公差改动影响 assembly + app 的 bundle/图纸面） | 同上联合跑已全包含并通过（623 passed / 0 failed / exit 0）；此前 `5841352` 合并树上单独 `-p aether-assembly -p aether-app` 为 **30 个测试结果块（28 测试二进制 + 2 doc-test）/ 214 passed / 0 failed**（`acceptance_app_asm_suite_final.txt`；review B5 订正：旧报告写 29/210 有误） | 同上 | **通过** |
| 三条计划判据逐条实测（带 B1 证据） | `tolerance_participates_in_dfm` / `step_pmi_entities_count` / `drawing_dimension_carries_tolerance` 全部 `ok`；B1 输出：产品 STEP `entity_graph={definitions:339, references:333, undefined_references:[]}`、GD&T zone 读回 `0.05 mm`、提交的证据文件同样空 undefined。日志：`acceptance_wp_i2_named_tests.txt` | `cargo test -j 1 -p aether-mcp --test wp_i2_tolerance_pmi -- --nocapture` / `cargo test -j 1 -p aether-kernel --test wp_i2_tolerance_pmi -- --nocapture` | **通过** |
| 出货入口实测（非测试代码） | 启动 `aether-app --serve` 后：`POST /api/evaluate`（tolerance+GD&T 模型）→ 200；`POST /api/export/stp` → 200 / **15,909 B AP242**，`DIMENSIONAL_SIZE_WITH_PATH=1 + GEOMETRIC_TOLERANCE=1 + DATUM_FEATURE=1`（`#340 = DIMENSIONAL_SIZE_WITH_PATH('bore_d','plus_minus_bounds:2.4000000E1/2.1000000E-2/-2.1000000E-2',#13)`）；`/api/mcp` DFM → `violation_count=1` + `DFM-TOL-002`；bundle → `bundle.drawing_dxf` 11,870 B 且含 `100 %%p0.02`；非法公差（inf / 上<下 / 单位不符）→ **422 + 明确原因**；无公差模型 → **0 PMI**。证据：`product_surface_probe.txt`、`product_pmi_export.stp`、`product_dfm_payload.json`、`product_drawing.dxf`、`product_bundle_summary.json` | 见 `product_surface_probe_console.txt` | **通过** |
| fmt / clippy | 本分支 tip：`cargo fmt --all -- --check` exit 0（`fmt_check.txt` 记录了命令与 exit code，review B5：旧空文件已替换）；`cargo clippy -j 1 -p aether-lang -p aether-assembly -p aether-mcp -p aether-kernel --all-targets -- -D warnings` exit 0（`clippy.txt`） | — | **通过** |

## 3. proven-red（基线 commit / 用例 / 修复前输出）

| 用例 | 基线 | 红型 | 退出码 | 基线证据摘要 |
|---|---|---|---|---|
| `tolerance_participates_in_dfm` | master `60db96a` | 运行期 FAIL（基线探针走 `/api/mcp` 产品面） | 101 | DFM payload 键为 `[content, feature_name, process, snapshot_step, source, status, supported, tool, violation_count, violations]`：无 `tolerance_violations`，0 条公差发现；`±0.001` 与无公差模型判定相同（M09「±0.02 仅元数据」） |
| `step_pmi_entities_count` | master `60db96a` | 运行期 FAIL（基线的 manufacturing bundle 导出） | 101 | `STEP bytes=15723`，PMI 实体名出现 **0** 次：文件声明 AP242，但 `±0.021` + `@datum` + `@geometric_tolerance` 一个都没进文件（`pmi_annotations` 全仓恒空） |
| `drawing_dimension_carries_tolerance` | master `60db96a` | 能力缺失 FAIL（只用 master 公开 API：`export_drawing_dxf` + `DimensionSeed::parameter`） | 101 | `DXF bytes=11853`，公差标记 **0**：master 的 `DimensionSeed` 只有 label/value/source，尺寸文本只能是裸名义值 |

> 说明：前两条基线探针只用 master 上已存在的产品入口（MCP `dispatch_mcp_tool`/bundle 导出），不是「新测试在旧代码上编译不过」式伪红；第三条是能力缺失探针（master 的 API 无法表达公差），与 WP-D4 的基线探针同类。**三条基线 raw 日志已随本包入库**（review B2 修复）：`proven_red_baseline_mcp_60db96a.log`、`proven_red_baseline_kernel_60db96a.log`，表头含 baseline worktree、commit、命令与 exit code；入库时因旧 `.gitignore` 的 `*.log` 规则使用 `git add -f`（现 master 已 un-ignore）。

## 4. 影响面

改动产品文件 **10 个** + 新测试 5 个 + 证据/草案（review B5 订正：lang 4 + assembly 3 + kernel 2 + mcp 1 = 10）：
- `crates/aether-lang/src/{tolerance.rs(新), ast.rs, parser.rs, lib.rs}`：公差模型快照 + 校验 + PMI 映射；解析器记录公差单位与单边带。
- `crates/aether-assembly/src/{tolerance.rs(新), dfm.rs, lib.rs}`：DFM 公差可行性、最坏情况叠加、检验表。
- `crates/aether-kernel/src/{hlr_drafting.rs, step_io.rs}`：图纸尺寸公差文本；AP242 PMI 注入 + census。
- `crates/aether-mcp/src/tools.rs`：模型校验（非法公差 → 求值前 Err）、DFM 工具公差发现 + 可选 worst-case、`inspect` 公差快照 + 检验表、bundle 的 AP242 PMI + 带公差 `drawing_dxf`。
- 新测试：`crates/aether-lang/src/tolerance.rs`（13 单测）、`crates/aether-assembly/src/tolerance.rs`（6 单测）、`crates/aether-assembly/tests/wp_i2_tolerance.rs`（4）、`crates/aether-kernel/tests/wp_i2_tolerance_pmi.rs`（8，含 B1 实体图闭合/GD&T 回读/证据文件自检）、`crates/aether-mcp/tests/wp_i2_tolerance_pmi.rs`（6，`step_pmi_entities_count` 含 B1 实体图/回读断言）= **37 条新测试**（B1 前为 34，审查修复 +3）。

- **契约零改动**：`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md` 与 master 逐字节相同（`git diff master..HEAD -- crates/aether-contracts docs/evidence/T15.0b_contract.md` 为空）。已有的 `UiParameterContract::tolerance_upper/lower` 字段被沿用，没有新增契约字段，因此无需 D-0xx 申请。
- **`tools/gate_s/**` 零改动**（用例只以草案 + case_change_record 提交）。
- **未删/未跳过任何既有测试，未改任何既有断言/容差**（`git diff 60db96a..HEAD -- crates` 中 `#[test]`/`#[ignore]` 删除数 = 0）。
- `Cargo.toml` / `Cargo.lock` 零改动（未新增依赖）。

## 5. 未覆盖 / 限制 / 需要 Lead 决策

> **独立审查第二轮复审（2026-12-07，`REVIEW.md` §6/§7）结论：「可信（阻塞项 0）」**——B1 悬空引用已修复（id 一次分配 + 实体图闭合 + GD&T zone 回读 0.05）、B2 raw 日志已入库且计数一致、B3–B5 已落实。复审残余观察的处置：① 3-crate 日志已补 HEAD/命令/exit code 表头（`acceptance_required_3crate_final.txt`）；② `step_entity_graph_closed` 仍是 Gate-S **提案**（`tools/gate_s` 未实现，应用前需 gate owner 落地，record 已注明）；③ REPORT 的旧 `.gitignore` 说明已改为"入库时旧规则 + master 已 un-ignore"；④ `.gitattributes` 使 `product_drawing.dxf`/`.stp` 在 fresh checkout 保持 blob 字节（11,870 / 15,909 B）。

**§5-0（已解决的历史回归说明，非本 WP 引入）：`master @ 5841352`（WP-K11）曾引入的 2 条回归已在 `master @ 567fba7` 修复。**
早期合并 `5841352` 时，纯 master 即存在 `wp_s4_invariants::chamfer_volume_change_sign_is_correct` 与 `wp_s10_mcp_decompile::mcp_decompile_reports_lossy` 两处失败（当时 raw 日志已入库：`master_pre_existing_red_wp_s4_chamfer.log`、`master_pre_existing_red_wp_s10_decompile.log`）；`567fba7` 修复后回归消失，最终 `master 9d95428` 合并树（`4918ffa`）的 5-crate 跑为 **92 块 / 623 passed / 0 failed**（`wp_i2_postmerge.log`）。

1. **AP242 PMI 是「可识别子集」，不是完整语义图**（显式披露）：写出/统计/读回 `DATUM_FEATURE`、`GEOMETRIC_TOLERANCE`、`DIMENSIONAL_SIZE_WITH_PATH` 三类实体并带真实数值，但 `target_face_ids` 为空、PMI 锚到 shape representation 而不是具体面/`SHAPE_ASPECT`/`TOLERANCE_ZONE` 子图，且没有 datum reference frame。R38 要求的下游 CAD 语义识别/标注 UI 未做（属 3–6 人月级的 PMI 数据链路+UI，本 WP 只交付公差语义链路与可数实体）。如需完整语义，建议单独立 WP（AP242 PMI 语义收口）并复用本次的 `attach_ap242_pmi` 注入点。
2. **HTTP `/api/export/drawing_dxf` 通道不带公差**：`crates/aether-app/src/server.rs` 不在本 WP write scope，它构造 `DimensionSeed::parameter`（无公差）。带公差的图纸当前走 MCP `aether_export_manufacturing_bundle` 的 `bundle.drawing_dxf`（有测试 `bundle_drawing_carries_tolerance`）。若 Lead 要 HTTP 图纸也带公差，需要允许改 `server.rs` 的两行接线（把 `@param` 公差传进 seed），**属一行级改动但不是本 WP 授权范围**，请裁决。
3. **装配间隙未与 mates/约束求解器联动**：最坏情况叠加是显式 API（nominal + 带符号贡献列表）与 DFM 工具可选参数，不会自动从 `mate()` 声明推导间隙链；TNP 的 face-id 选择器与公差面绑定也没打通（目标面为空，见 §5-1）。
4. **公差传播/全局容差**：布尔/特征链上的公差传播、缝合容差（R24 / WP-K9）不在本 WP；`ToleranceModel` 是"声明级"快照，不是几何/拓扑容差网络。
5. **DFM 工艺能力阈值是文档化策略常数**（CNC band 0.1 / 0.02 mm；注塑 0.2 / 0.05 mm，集中在 `ToleranceCapability`），不是实测能力库；Lead 若要不同口径，只改一处并有测试随动。另：公差 DFM 与几何 DFM 合并后 `violation_count` 会随模型公差变化（新能力使然）——既有测试的模型均无公差，未受影响（见 §2 套件）。
6. **GD&T 的校验边界（review B3 补写）**：`@geometric_tolerance(kind = "...")` 的 `kind` 字符串**不做 GD&T 白名单校验**（任意字符串都会写成 `GEOMETRIC_TOLERANCE('X',…)`）；`datum` 引用只拼进 description 字段（`KIND|datums:A`），**不解析、不校验**对应 `@datum` 是否存在；两者都是"只存不校验"的诚实子集，下游若要求语义合法性需另立校验层。
7. **角度公差被部分静默跳过（review B3 补写）**：`ToleranceModel` 接受角度公差并把它放进检验表（方法="角度仪/CMM"），但 DFM 的 `audit_tolerance_feasibility` 与 STEP dimensional-size 都只处理 `Linear`（`dfm.rs` / `tolerance.rs` 显式按维度过滤），**跳过时没有 warning**——这是当前有意的范围限制（角度公差的可制造性阈值未定义），已在测试 `angle_tolerance_is_kept_as_angular_not_forced_to_mm` 中把"无线性 PMI"钉住；若 Lead 要求角度公差也参与 DFM/PMI，需定义角度工艺能力与 AP242 angular-size 语义。
8. **检验表**只有参数/名义/上下偏差/方法与成本等级，没有 CMM 采样点、测头方向或测量程序输出（CMM 编程属另一层）。
9. **Gate-S 用例变更需 Lead/gate owner 批准后落地**：`case_change_records/WP-I2.json` 明确「修改 C-AUDIT-M09-pmi-fast 的模型（plain box → tolerance/GD&T model）并把 oracle 收紧为参数命名实体子串」，理由是任务动作 3；本 WP 未改 `tools/gate_s/**`。请 Lead 决定是否接受该变更（若不接受，则冻结用例会与任务要求相矛盾，需要 Lead 另定）。
