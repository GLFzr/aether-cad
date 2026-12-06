# WP-I2 报告 — 公差 / GD&T / PMI（M09 / R56，档 2）

- 分支 `task/WP-I2`；基线 master **`60db96a`**（创建 worktree 时的 master = WP-D4 最新）。
- 代码+测试提交：`4c7ff73`（aether-lang 公差模型 + PMI 映射）、`8bf1529`（DFM 公差 + 最坏情况叠加 + 检验表）、`516fc98`（AP242 PMI 注入 + 图纸公差文本）、`e4d5696`（MCP 集成：DFM/PMI/图纸/检验表产品面）。
- 收尾 `git merge master`：合并 `aaf2bcf`（WP-K7 曲面图元；只改 `exact_brep.rs`/`evaluator.rs` 及 K7 测试，**未触碰**本 WP 的公差/PMI/图纸路径），merge commit `2ac9913`，无冲突；合并树重跑全套件（见 §2）。
- 私有构建目标 `G:/newcad/target/wt/WP-I2`（proven-red 基线树 `G:/newcad/target/wt/WP-I2-red`）；cargo 一律 `-j 1`、`RUST_TEST_THREADS=1`。
- 证据目录 `docs/evidence/waves/WP-I2/`：`REPORT.md`、`proven_red.json`、两条基线探针源码 + 基线日志、`gate_s_case_draft.json`、`acceptance_*.txt`；Gate-S 变更记录 `docs/evidence/gate_s/case_change_records/WP-I2.json`。

**报数（V3 §1 口径）**：**`fixed = 1 / 1`**（register M09 的「无公差/GD&T 模型 + AP242 PMI」能力真做出：公差进入模型快照并参与 DFM / 最坏情况间隙 / 图纸 / 检验表，且 AP242 STEP 带可数、可读回、与参数对应的 PMI 实体；M09 的 why 里点名的「AP242 PMI 数据链路、公差传播、检验表」三条中，数据链路与检验表已交付）；**`resolved = 0`**（M 类能力缺失，没有用「显式拒绝」消解任何一条）；**`not_covered = 1`**（R56 的「装配」子项：最坏情况间隙是显式 API/DFM 可选参数，未与装配 `mate()`/约束求解器自动联动；其余 §5 列出的限制属本 WP scope 外或档 3 条目，不按 register 条目计）。

## 1. 做了什么（逐条对应 WP-I2 动作 1–4）

### 1.1 公差语义一等公民（动作 1）

| 消费者 | 落地 | 证据（测试） |
|---|---|---|
| **模型快照**（名义值/上下偏差） | `aether-lang/src/tolerance.rs` 新增 `ToleranceModel` / `ParameterTolerance`：每个带公差的 `@param` 一行，含 `nominal`、**有符号** `upper_deviation` / `lower_deviation`、参数单位、声明形式（`±` 对称 / 显式单边）、物理量类别（Linear/Angular）、源 span；同时提供 `nominal_mm()/upper_deviation_mm()/lower_deviation_mm()/format_deviations()` 四个消费者共用口径。**无公差的参数不产生行**（不是零宽带）。 | `cargo test -p aether-lang --lib tolerance`：13 条（对称/单边/单位换算/非有限拒绝/上<下拒绝/缺半带拒绝/角度/空模型/PMI 映射等） |
| **DFM**（窄公差提示高精度/成本） | `aether-assembly/src/dfm.rs` 新增文档化的 `ToleranceCapability`（Cnc3Axis：band < 0.1 mm → WARNING、< 0.02 mm → ERROR；注塑：0.2 / 0.05）与 `DfmAuditor::audit_tolerance_feasibility`、`audit_part_with_tolerances`（几何规则 + 公差规则合并；工具构造体照旧显式拒绝）。`±0.001` 的孔 → `DFM-TOL-002` ERROR「needs grinding/EDM/honing and 100 % inspection」，消息含参数名、band、工艺能力；`±0.2` 无限窄报警。 | `tolerance_participates_in_dfm`（MCP 产品面）+ `aether-assembly/tests/wp_i2_tolerance.rs` |
| **间隙/干涉**（最坏情况公差叠加） | `aether-assembly/src/tolerance.rs` `worst_case_clearance(nominal, model, contributions)`：算术 worst-case（所有贡献同时取最坏极限；**明确不是 RSS 统计**），返回 min/max gap、band、`interference_possible`、逐贡献极值；贡献必须指向模型中**带公差**的线性参数（没声明公差 ≠ 精确，拒绝而不是当 0）。DFM 工具可选参数 `worst_case_clearance` 直接消费同一快照。 | `worst_case_clearance_catches_tolerance_interference`（assembly）+ `worst_case_clearance_is_answered_from_the_tolerance_snapshot`（MCP） |
| **图纸**（DXF TEXT/DIMENSION 可见） | `aether-kernel/src/hlr_drafting.rs`：`DimensionTolerance`（校验 finite / upper >= lower）+ `DimensionSeed::tolerance` + `parameter_with_tolerance()`；DXF 尺寸文本写成 `90 %%p0.02`（DXF R2000 的 `%%p` 正负号控制码）或 `40 +0.05/0`，SVG 写 Unicode `90 ±0.02`；`DimensionMatchReport` 同时暴露 `tolerance`。无公差尺寸仍是裸名义值。 | `drawing_dimension_carries_tolerance`（kernel）+ `bundle_drawing_carries_tolerance`（MCP bundle 的 `drawing_dxf`） |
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
| `cargo test -j 1 -p aether-lang -p aether-mcp -p aether-kernel` 全绿；既有测试一个不少 | **合并 master `aaf2bcf`（WP-K7）后：52 个测试二进制 / 261 passed / 0 failed / exit 0**（日志 `acceptance_required_suite_final.txt`）。**再合并 master `5841352`（WP-K11）后**（`--no-fail-fast` 跑完 52 个二进制）：**259 passed / 2 failed**，两条红**全部是 master 预存红（WP-K11 合并引入，与 WP-I2 无关）**：①`aether-lang --test wp_s4_invariants chamfer_volume_change_sign_is_correct`；②`aether-mcp --test wp_s10_mcp_decompile mcp_decompile_reports_lossy`（重建体积 182571.59 mm³ 与两条 backend pin 差 0.4%，是 WP-K11 tessellation/布尔改动造成的 pin 漂移）。两条都在 `G:/newcad` **纯 master 树**（HEAD `5841352`、`crates` 干净）上单独复现 FAILED（exit 101，日志 `master_pre_existing_red_wp_s4_chamfer.log`、`master_pre_existing_red_wp_s10_decompile.log`）。本 WP 7 条验收测试在该合并树上 **全部 ok**；本 WP 未改 `evaluator.rs`/`tessellator.rs`/chamfer/布尔/decompiler 相关代码，修复它们超出本 WP 授权范围（见 §5-0）。`git diff 60db96a..HEAD -- crates \| grep '^-' \| grep -c '#\[test\]\|#\[ignore\]'` = **0**（未删/未跳过任何既有测试） | `acceptance_required_suite_wp_k11_merged.txt` | **通过（除 2 条 master 预存红）** |
| `-p aether-assembly -p aether-app` 无回归（公差改动影响 assembly + app 的 bundle/图纸面） | **29 个测试二进制 / 210 passed / 0 failed / exit 0**（WP-K11 合并树；日志 `acceptance_app_asm_suite_final.txt`） | 见日志 | **通过** |
| 出货入口实测（非测试代码） | 启动 `aether-app --serve` 后：`POST /api/evaluate`（tolerance+GD&T 模型）→ 200；`POST /api/export/stp` → 200 / **15,909 B AP242**，`DIMENSIONAL_SIZE_WITH_PATH=1 + GEOMETRIC_TOLERANCE=1 + DATUM_FEATURE=1`（`#340 = DIMENSIONAL_SIZE_WITH_PATH('bore_d','plus_minus_bounds:2.4000000E1/2.1000000E-2/-2.1000000E-2',#13)`）；`/api/mcp` DFM → `violation_count=1` + `DFM-TOL-002`；bundle → `bundle.drawing_dxf` 11,870 B 且含 `100 %%p0.02`；非法公差（inf / 上<下 / 单位不符）→ **422 + 明确原因**；无公差模型 → **0 PMI**。证据：`product_surface_probe.txt`、`product_pmi_export.stp`、`product_dfm_payload.json`、`product_drawing.dxf`、`product_bundle_summary.json` | 见 `product_surface_probe_console.txt` | **通过** |
| fmt / clippy | `cargo fmt --all -- --check` exit 0；`cargo clippy -j 1 -p aether-lang -p aether-assembly -p aether-mcp -p aether-kernel --all-targets -- -D warnings` exit 0（日志 `clippy.txt`） | — | **通过** |

## 3. proven-red（基线 commit / 用例 / 修复前输出）

| 用例 | 基线 | 红型 | 退出码 | 基线证据摘要 |
|---|---|---|---|---|
| `tolerance_participates_in_dfm` | master `60db96a` | 运行期 FAIL（基线探针走 `/api/mcp` 产品面） | 101 | DFM payload 键为 `[content, feature_name, process, snapshot_step, source, status, supported, tool, violation_count, violations]`：无 `tolerance_violations`，0 条公差发现；`±0.001` 与无公差模型判定相同（M09「±0.02 仅元数据」） |
| `step_pmi_entities_count` | master `60db96a` | 运行期 FAIL（基线的 manufacturing bundle 导出） | 101 | `STEP bytes=15723`，PMI 实体名出现 **0** 次：文件声明 AP242，但 `±0.021` + `@datum` + `@geometric_tolerance` 一个都没进文件（`pmi_annotations` 全仓恒空） |
| `drawing_dimension_carries_tolerance` | master `60db96a` | 能力缺失 FAIL（只用 master 公开 API：`export_drawing_dxf` + `DimensionSeed::parameter`） | 101 | `DXF bytes=11853`，公差标记 **0**：master 的 `DimensionSeed` 只有 label/value/source，尺寸文本只能是裸名义值 |

> 说明：前两条基线探针只用 master 上已存在的产品入口（MCP `dispatch_mcp_tool`/bundle 导出），不是「新测试在旧代码上编译不过」式伪红；第三条是能力缺失探针（master 的 API 无法表达公差），与 WP-D4 的基线探针同类，日志保存在 `docs/evidence/waves/WP-I2/proven_red_baseline_*.log`。

## 4. 影响面

改动产品文件 8 个 + 新测试 5 个 + 证据/草案：
- `crates/aether-lang/src/{tolerance.rs(新), ast.rs, parser.rs, lib.rs}`：公差模型快照 + 校验 + PMI 映射；解析器记录公差单位与单边带。
- `crates/aether-assembly/src/{tolerance.rs(新), dfm.rs, lib.rs}`：DFM 公差可行性、最坏情况叠加、检验表。
- `crates/aether-kernel/src/{hlr_drafting.rs, step_io.rs}`：图纸尺寸公差文本；AP242 PMI 注入 + census。
- `crates/aether-mcp/src/tools.rs`：模型校验（非法公差 → 求值前 Err）、DFM 工具公差发现 + 可选 worst-case、`inspect` 公差快照 + 检验表、bundle 的 AP242 PMI + 带公差 `drawing_dxf`。
- 新测试：`crates/aether-lang/src/tolerance.rs`（13 单测）、`crates/aether-assembly/src/tolerance.rs`（6 单测）、`crates/aether-assembly/tests/wp_i2_tolerance.rs`（4）、`crates/aether-kernel/tests/wp_i2_tolerance_pmi.rs`（5）、`crates/aether-mcp/tests/wp_i2_tolerance_pmi.rs`（6）= **34 条新测试**。

- **契约零改动**：`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md` 与 master 逐字节相同（`git diff master..HEAD -- crates/aether-contracts docs/evidence/T15.0b_contract.md` 为空）。已有的 `UiParameterContract::tolerance_upper/lower` 字段被沿用，没有新增契约字段，因此无需 D-0xx 申请。
- **`tools/gate_s/**` 零改动**（用例只以草案 + case_change_record 提交）。
- **未删/未跳过任何既有测试，未改任何既有断言/容差**（`git diff 60db96a..HEAD -- crates` 中 `#[test]`/`#[ignore]` 删除数 = 0）。
- `Cargo.toml` / `Cargo.lock` 零改动（未新增依赖）。

## 5. 未覆盖 / 限制 / 需要 Lead 决策

**§5-0（阻塞级披露，非本 WP 引入）：master `5841352`（WP-K11 合并）在 `-p aether-lang` 上是红的。**
`cargo test -j 1 -p aether-lang` 唯一失败：`wp_s4_invariants::chamfer_volume_change_sign_is_correct`（`crates/aether-lang/tests/wp_s4_invariants.rs:205`，实测 chamfer 体积变化 19.09 mm³，落在闭式解 200 mm³ 的接受带 [100,600] 之外）。复现证据：在 `G:/newcad` **纯 master 树**（HEAD `5841352`、`crates` 无未提交改动）上运行同一测试同样 FAILED（exit 101，日志 `master_pre_existing_red_wp_s4_chamfer.log`）。本 WP 未改 `evaluator.rs`/`tessellator.rs`/chamfer/布尔路径；`aaf2bcf`（WP-K7）合并树上该套件是 **261 passed / 0 failed**，所以红是 WP-K11 合并引入的跨 WP 回归。**请 Lead 派给 WP-K11 owner 修复**（或裁决接受该 master 预存红）；本 WP 不越权修改（红线：不跨包顺手修）。

1. **AP242 PMI 是「可识别子集」，不是完整语义图**（显式披露）：写出/统计/读回 `DATUM_FEATURE`、`GEOMETRIC_TOLERANCE`、`DIMENSIONAL_SIZE_WITH_PATH` 三类实体并带真实数值，但 `target_face_ids` 为空、PMI 锚到 shape representation 而不是具体面/`SHAPE_ASPECT`/`TOLERANCE_ZONE` 子图，且没有 datum reference frame。R38 要求的下游 CAD 语义识别/标注 UI 未做（属 3–6 人月级的 PMI 数据链路+UI，本 WP 只交付公差语义链路与可数实体）。如需完整语义，建议单独立 WP（AP242 PMI 语义收口）并复用本次的 `attach_ap242_pmi` 注入点。
2. **HTTP `/api/export/drawing_dxf` 通道不带公差**：`crates/aether-app/src/server.rs` 不在本 WP write scope，它构造 `DimensionSeed::parameter`（无公差）。带公差的图纸当前走 MCP `aether_export_manufacturing_bundle` 的 `bundle.drawing_dxf`（有测试 `bundle_drawing_carries_tolerance`）。若 Lead 要 HTTP 图纸也带公差，需要允许改 `server.rs` 的两行接线（把 `@param` 公差传进 seed），**属一行级改动但不是本 WP 授权范围**，请裁决。
3. **装配间隙未与 mates/约束求解器联动**：最坏情况叠加是显式 API（nominal + 带符号贡献列表）与 DFM 工具可选参数，不会自动从 `mate()` 声明推导间隙链；TNP 的 face-id 选择器与公差面绑定也没打通（目标面为空，见 §5-1）。
4. **公差传播/全局容差**：布尔/特征链上的公差传播、缝合容差（R24 / WP-K9）不在本 WP；`ToleranceModel` 是"声明级"快照，不是几何/拓扑容差网络。
5. **DFM 工艺能力阈值是文档化策略常数**（CNC band 0.1 / 0.02 mm；注塑 0.2 / 0.05 mm，集中在 `ToleranceCapability`），不是实测能力库；Lead 若要不同口径，只改一处并有测试随动。另：公差 DFM 与几何 DFM 合并后 `violation_count` 会随模型公差变化（新能力使然）——既有测试的模型均无公差，未受影响（见 §2 套件）。
6. **检验表**只有参数/名义/上下偏差/方法与成本等级，没有 CMM 采样点、测头方向或测量程序输出（CMM 编程属另一层）。
7. **Gate-S 用例变更需 Lead/gate owner 批准后落地**：`case_change_records/WP-I2.json` 明确「修改 C-AUDIT-M09-pmi-fast 的模型（plain box → tolerance/GD&T model）并把 oracle 收紧为参数命名实体子串」，理由是任务动作 3；本 WP 未改 `tools/gate_s/**`。请 Lead 决定是否接受该变更（若不接受，则冻结用例会与任务要求相矛盾，需要 Lead 另定）。
