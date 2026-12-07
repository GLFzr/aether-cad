# Phase 16 Lead 决策记录（可审计）

> 每个"扩大 write scope / 改动既有期望值 / 接受降级"的裁决都在此留痕，供审查代理交叉核对。

## D-001 WP-S5 扩范围（2026-12-06）
批准 WP-S5 在以下范围外新增写权限（原 scope：exact_features.rs + evaluator.rs）：
- `crates/aether-kernel/src/brep.rs`（仅 `extrude_polygon_brep` 顶点内缩 hunk）
- `crates/aether-kernel/src/exact_boolean.rs`（仅 `extrude_polygon_exact` 顶点内缩 hunk）
- `crates/aether-kernel/tests/auto_kernel.rs`（仅 1 条 occt-gated 既有测试期望值 `d=h·tanα/√2` → `d=h·tanα`；容差 1e-9 不放宽）
依据：wp-s5 实测根因不在 exact_features.rs；两处副本同修是正确性要求；旧期望值断言的是缺陷值（旧体积 391724.83 与旧几何 rel 1e-15），改期望值是修复必然结果，非"改绿"。

## D-002 WP-S3 扩范围 + 凸性口径（2026-12-06）
- 批准新增 `crates/aether-kernel/src/exact_tessellator.rs`（仅按 `TopoOrientedCoEdge.orientation` 修正切向符号的 ~3 行）。
- 确认口径：**孔口圆边是凸边**（材料楔角 90°/外二面角 270°），期望凸边数 = 12 箱棱 + 2 孔口圈 = **14**；审计 E45「孔口实为凹」结论判为错误，REPORT §2 必须给独立推导。
- 要求：15 条边中的 1 条柱面缝边必须显式处理/断言，不许静默混入 convex 计数。

## D-003 WP-S6 扩范围 + 补 S08（2026-12-06）
- 批准新增 `crates/aether-mcp/src/tools.rs`（rollback 越界 `requested.min(last)` 夹取 → 显式错误；`server.rs:348-353` 既有断言该夹取的测试允许改期望值并写理由）、`crates/aether-kernel-occt/src/primitives.rs`（create_box 负 extent → Err）。
- S08 补齐为判据：未知单位 Err、重名参数 Err、@param min/max 生效、非 ASCII 标识符 Err，各带 proven-red。
- 更正 scope：`crates/aether-kernel/src/primitives.rs` 不存在；解析内核守卫落在 `tessellator.rs`、chamfer 落在 `healing.rs`（接受）。

## D-004 WP0.4 文档裁决（2026-12-06）
- README 原「导出可复现的 AP242 STEP」降调为「schema 未统一（OCCT=AP214）」：**接受**。理由：WP0.3 的 B 路线（真 AP242）未完成前，README 不得声称 AP242（诚实优先）；D01 条目即"schema 随句柄所有者分叉"。
- README tagline「assembly/simulation toolkit」与 §2.3「不是装配设计」的冲突：**推迟到 WP-X2** 统一改写，WP0.4 已加"tagline 不构成能力承诺"注记。
- README 自述数字（57/25 vs 75/7 等）：**归 WP-S13** 用 docs_consistency_gate 自动生成，禁止手改。

## D-005 WP-S1 dxf 行为变更（2026-12-06）
接受 `dxf 导出 200+0B → 501`（空载荷是错误，不是合法产物）；仓库内无测试/前端依赖空 dxf。

## D-007 WP0.1 扩范围追认（2026-12-06）
V3 §4.1 的 scope 列只写 `docs/evidence/T15.0b_contract.md`，但 WP0.1 的判据要求"每条款有对应测试名"，测试必须可执行。
**追认**：允许在 `crates/aether-contracts/**` 新增契约的可执行形式（`src/contract_v3.rs` + `tests/contract_v3.rs`）与 lib.rs 导出；产品代码（kernel/lang/app）仍 0 改动（已由审查复核）。
审查提出的低危缺陷（五条通道笔误、clause_to_test 不存在的测试名、Percent 未校验、内存 schema None 未强制）要求 wp01 在合并前修掉。

## D-008 文档/契约包的 proven-red 豁免（2026-12-06）
V3 §3 要求每个 WP 交 `proven_red.json`。对**纯文档/契约规格包**（WP0.1、WP0.4、WP-S13、WP-X2 一类）没有"修复前跑红"的可执行判据，允许以**对抗性变异证据**替代：把新增校验逻辑改坏 → 对应测试变红 → 按 sha256 还原 → 复绿（WP0.1 已交 mutation1/2 日志）。
豁免必须写进该 WP 的 REPORT §3，且变异记录落盘可复核；**产品代码包不适用本豁免**。

## D-009 Gate-S 用例补录节奏（2026-12-06）
WP0.2 在基线时不存在，因此 W0/W1 期间的 WP（S1/S3/S5/S6/S10/D1）的"四件套第 4 件（Gate-S 用例）"由 **W1 收尾后的统一补录任务**完成（一个 agent 把各 WP 的判据映射成 `tools/gate_s/cases/w1_<WP>_*.json` 并跑 fast 核对 lie 不升）。补录任务必须：①每条用例挂 register_id；②`--fast` 四数记录；③新增用例若对修复前状态为 LIE，则它同时也是该 WP 的"产品级 proven-red"。

## D-011 WP-S3 行为基线重采追认（2026-12-06）
WP-S3 修复凸性标签后，`crates/aether-app/tests/fixtures/spec_baseline_volumes.json` 中 2 个装配件（01_Chassis_Monocoque、21_Brake_Caliper_6Piston）的体积发生变化（−7.0e-4 / −6.8e-3 rel），**追认**重采这 2 个数值为行为基线变更。
依据（审查已独立复核）：①产品代码回退到 `0f8e5cc` 时旧 fixture 值被精确复现（rel 0.0）；②其余 80/82 件逐位不变；③选边差异表明修前漏选凸边导致少倒角；④记录在 `docs/evidence/baseline_changes/ledger.jsonl` 2 行。
约束（已执行）：只改这 2 个数、未改断言逻辑/容差、未删测试。此类"修复导致的既有期望值变更"必须走本台账，不许静默改绿。

## D-010 Gate-S 断言 additive 扩展（2026-12-06）
批准 WP0.3 在 `tools/gate_s/model.py` **新增**一类断言 `bundle_schema_matches_file`（bundle 报告 schema == STEP 文件 FILE_SCHEMA 实测），并新增 `tools/gate_s/cases/wp03_schema.json`。
约束：只新增不改既有断言/既有 case/baseline 口径；必须带负向对照（旧行为自称 AP242 实写 AP214 时该断言必须判 FAIL）；记录 `docs/evidence/gate_s/case_change_records/WP0.3.json`。

## D-012 WP-K3 扩范围追认 + 未接线项记账（2026-12-06）
- 追认 WP-K3 超出 V3 §4.3 scope 列的改动（kernel-occt 的 budget/lib/features/boolean/io 与 kernel/auto_kernel.rs、新增测试）；理由：R03 预算需贯穿 OCCT 特征路径、R04 句柄释放需在桥层落地，最小闭环无法只改 auto_kernel.rs 一个文件。
- **R02/R03 端到端接线（evaluator/server 调预算 API、失败返回部分结果）未做**：属合法推迟，但**不得据此关闭 register R02/R03**；后续由 WP-K5 的 server 面或独立小 WP 接线。记录在案，最终报告必须列出该缺口。
- 审查 C1（命名判据测试未绑定 AutoKernel 集成路径）要求合并前修正：命名测试必须在"回退真修复"时变红。

## D-013 Gate-S 仪器返工（2026-12-06）
独立审查 rev-02 判定 WP0.2「有条件可信」并抓出 2 阻塞 + 4 高危：
1) 冻结后删除 3 条 LIE 用例（C-AUDIT-M06/M09/D04-fast）无 case_change_record，lie 81→78；
2) `status_on_failure` 断言不解析 "4xx|5xx" → 37 条用例该断言恒为 0 通过；
3) must_fail 忽略 no_stale_state 等断言；4) refused 把 5xx/M 类兜成 resolved；5) inertia/min_distance 只验存在；6) gates.sh 未把 Gate-S 纳入硬门。
**处置**：派 gate-fix 返工（恢复 3 条用例、修断言、M 类 refused 不计 resolved、重跑 v2 baseline/full、打 `gate-s/baseline-v2` tag）。**在 gate-fix 交付前，Gate-S 的所有数字只能作参考，不作为结算依据。**

## D-014 WP-S10 扩范围追认（2026-12-06）
- 批准 WP-S10 在 `crates/aether-mcp/src/tools.rs` 仅改 `aether_decompile_step_to_dsl` 一个 arm（加 MCP 层 lossy/unsupported 语义）+ 新增 MCP 测试；理由：诚实若只停在库层，产品出口仍是"成功但错"。
- 批准新增确定性排序（aag.rs/recognizer.rs）与 `decompiler_output_is_byte_identical_across_runs`；理由：同输入体积在 718036.47/722196.91 间波动属不可复现，必须钉死。
- Cargo.lock 仅 +1 行 test-only dev-dep：接受。

## D-015 WP0.3 vendor cadrum 追认（2026-12-06）
批准 WP0.3 的 B 路线落地方式：`vendor/cadrum`（版本 0.9.2）+ 根 `Cargo.toml` 的 `[patch.crates-io]` + `Cargo.lock` 去 source/checksum（-2 行）。补丁仅 `vendor/cadrum/src/ffi.cpp` 一处（`DESTEP_Parameters.WriteSchema=AP242DIS` + legacy `write.step.schema`）。
依据：B 路线实测两构建都写 `AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF`，导出→回读体积 rel 1.5e-16/2.9e-16；这是"真 AP242"而非声明。
约束：vendor 必须与 crates.io 0.9.2 只差该补丁（审查已逐行比对）；`ap242` 请求旗标保留但**不得**在文件为 AP214 时声称 AP242（schema 字段用实测值）。

## D-016 WP-S13 契约附录追认（2026-12-06）
V3 §5.2.3 规定"不碰契约"，但 §12b 的 3 条勘误（#1/#6/#7）正文位于 `T15.0b_contract.md`。**追认**：允许以"只增不改"的 **Contract v3.1 附录**形式追加更正，不改 D1–D16 与 v3 正文；文末追加、逐条标注来源（§12b 编号）与生效时点。

## D-017 WP-K6 契约 v3.2 只增不改授权（2026-12-06）
WP-K6 要求给 `GeometryKernelTrait` 加 rotate/scale，但该 trait 在**契约 crate** `aether-contracts/src/lib.rs`（红线 2 禁止代理自行修改）。
**授权**（只增不改）：①trait 加 2 个**带默认实现**的方法（默认 `Err(Unsupported)`，不破坏既有 D11 20 方法路由矩阵）；②`ConstructiveOpKind` 加 `Transform` 变体，允许因枚举穷尽性补 arm（所有受影响文件必须在 REPORT §4 列出）；③契约文档文末追加 **Contract v3.2 附录**（D11 #21/#22 + Transform 语义），不改既有条款。
口径：scale 绕原点；rotate axis 接受 x/y/z 字符串、角度制；容差解析 1e-12 / OCCT 1e-6（后端差异写注释，不许统一放宽）。

## D-018 Gate-S must_fail 判定口径追认（2026-12-06）
rev-02b 发现 `must_fail` 用例中"要求失败且干净地 4xx"被判为 PASS（而非 GATE_S_SPEC:58 字面的 REFUSED），影响 14/67 条，`fixed_ratio` 0.475→0.376（严格口径）。
**裁决**：行为正确性优先——"非法输入被正确拒绝"属于**行为正确（PASS）**，不是"能力拒绝（REFUSED）"。但为防 fixed_ratio 虚高，仪器必须：
1) 给这类 PASS 打标 `pass_required_rejection` 并在报告中单列计数；
2) 同时报告 `fixed_ratio_strict`（排除 required-rejection 后的 pass/total）；
3) 能力缺失型拒绝（M/S 类"做不到"）仍记 REFUSED/UNKNOWN 且不计 resolved（D-013 口径不变）。

## D-019 文档数字单一数据源（2026-12-06）
- `docs/evidence/docs_gate/test_counts.json` 为**唯一数字源**（Lead 每波更新，`source` 字段注明数据出处与是否 cargo 实测）；`tools/docs_gate/gen.py` 生成文档数字块，`check.py` 比对，**禁止手写数字**。
- Gate-S 数字分两层：v1（修复前基线，`report_baseline.json`/`report_full.json`）与 v2（W1 基线，`*_v2.json`，tag `gate-s/baseline-v2`），文档必须分别标注，不得混用。
- README 中已删除的 3 组历史统计数字（M10）：**接受删除**（不可复现的历史数字比没有更糟）；保留的只需与 test_counts.json 一致。

## D-020 WP-K6 AutoKernel 路由追认（2026-12-06）
WP-K6 在 `crates/aether-kernel/src/auto_kernel.rs` 增加 +38 行 transform 路由（按 handle 归属选择后端，不造桥）。虽未在 D-017 逐字列出，但**必需**：否则 OCCT 句柄上的 transform 无法走产品路径。**追认**，且已在 REPORT §4.3 记录；回退会让 OCCT transform 显式失败，不可接受。

## D-021 WP-I4 平台分档 fixture 追认（2026-12-06）
WP-I4 需要在 Ubuntu 上验证 CI。既有 `spec_baseline_volumes.json` 的 Windows 采集值与 Linux 实测差 9.87e-7（仅 02_Front_Bumper_Apron，跨平台浮点求和顺序），旧容差 1e-7 在 Linux 必红。
**裁决（方案 D，拒方案 C）**：fixture 改成**平台感知**——82 件原 Windows `volume_mm3` 逐字节保留，新增 `volume_mm3_linux`（Linux 实测），测试按 `target_os` 取本平台记录，**容差 1e-7 一行未放宽**；旧格式缺平台记录时 WARN + 回退 canonical（不静默）。
**追认**：写范围扩到 `crates/aether-app/tests/fixtures/spec_baseline_volumes.json` 与 `spec_parameterization_eval.rs`（比较逻辑）；fixture 顶层 `captured_from`/`note` 被删属不当，必须恢复或补记。
记账要求：`docs/evidence/baseline_changes/ledger.jsonl` 必须追加一行（82 条平台期望值新增，rel_delta 记录 9.87e-7），并补 `proven_red.json`（结构化红证据）。

## D-022 WP-S12 既有断言更新追认（2026-12-06）
WP-S12 使 IGES 真正写出实体后，两处既有断言被更新：
1) `crates/aether-mcp/src/server.rs` bundle 单元格：原"IGES 必须为空"→"非空 + entity_count>0"（**加强**，因为 M26 修好后空才是错的）。
2) `crates/aether-app/tests/wp_s1_status_honesty.rs` 空载荷控制：IGS 因已能写实体而不再空，改用仍为空的 `/api/export/dxf` 作为空载荷控制，IGES 改证 200+DE 记录。
**追认**：两处均属"M26 修复后期望值必须随产品行为变更"，且没有放宽断言（第一条加强、第二条保留同等强度的"空载荷→非 2xx"覆盖）。记录进 REPORT §4 与 case_change_records。

## D-023 WP-K4 产品接线缺口记账（2026-12-06）
WP-K4 的圆角可行性预检在库层完成，但**产品快照拿不到降级通道**：`auto_kernel.rs:630/647` 把 `Some(warning)` 丢成 `None`，`evaluator.rs:997` 解构时丢弃。
**裁决**：本 WP 不扩到该接线（K4 写域只有 features.rs），但这是**诚实缺口**，必须由 **WP-K5**（六通道 + AutoKernel 诚实化）接入：把 OCCT 的 warning/degraded 传进 snapshot（D17 五字段）。在 K5 复查前，register 的 S05/S09 不算完全关闭。
另记录：K4 的 max-safe 估算器是解析侧 bbox 代理移植（曲面弦近似、凹边同公式、多圆角干涉不计、未复测 469 边真实件），保守方向可接受，但 REPORT 必须写明"非真滚动球证明"。

## D-024 WP-K4 D15 语义偏离追认（2026-12-06）
`docs/evidence/T15.0b_contract.md:222`（D15 决策1）写"成功返回 `(handle, None)`"，而 WP-K4 的 `features.rs:176-181` 在"部分可行圆角"时返回 `(handle, Some(warning))`。
**裁决**：接受该偏离。理由：D17 要求降级必须显式；部分圆角成功但跳过了边，属于"成功但降级"，必须带 reason。**后续以 Contract v3.3 附录更正 D15**（把"成功即 None"改为"成功且无降级为 None；部分成功必须带 warning/degraded"），由 WP-K5 或专门勘误包完成。
同时重申 D-023：产品快照目前丢弃该 warning，**在 K5 接线前，对外不得声称 S09 已在产品层修好**；register S09 保持 open。

## D-025 WP-K2 契约 v3.3 只增不改授权（2026-12-06）
V3 §4.3 要求 WP-K2 暴露 `within_sphere/within_box/normal_parallel`，但契约无 `WithinBox` 变体。**授权**：`crates/aether-contracts/src/lib.rs` **只增不改**地加 `WithinBox { min, max }` 变体 + 必要方法/默认实现；`T15.0b_contract.md` 文末追加 **Contract v3.3 附录**（包含判定、min>max→Err、非有限→Err）；允许改两后端 selector.rs 与 parser/evaluator 接线 + 新测试。所有受影响文件在 REPORT §4 全列。

## D-026 WP-K2 top_k=0 极值集哨兵追认（2026-12-06）
`faces(axis_max(+Z))` 原默认 `top_k=4` 是 A10 的另一半根因。WP-K2 把默认改为 `top_k=0` 哨兵，语义="与最大投影分并列的全部元素"（显式 `top_k>0` 保持旧语义）。
**追认**：文档/注释必须写清；REPORT §2 必须给对照（`faces(axis_max)` 盒+孔=1 个顶面；`edges(convex && axis_max(+Z))` 盒+孔=5 条并列边——注意这比旧行为多 1 条，必须显式披露并有测试，不许静默变化）。

## D-027 WP-S4 既有期望值更新追认（2026-12-06）
WP-S4 的不变量层让"静默自愈/静默缩径"变成显式 Err，因此两处既有测试期望值必须更新（均在 WP-S4 声明 scope 外，同 D-022 先例）：
1) `golden_cad_benchmarks::gold_04`；
2) `aether-mcp server::test_ai_mistake_noop_boolean_and_auto_heal`。
**追认**：两处均为"从静默成功 → 显式拒绝"的**加强**（机制仍被 kernel 级测试覆盖，不是删除覆盖）。REPORT 已写理由 + `baseline_changes/ledger.jsonl` 2 行。
另记账：产品级 `aether_trigger_self_healing_loop` 对圆角实际不再可达（analytic 自愈目标半径 0.98*span 仍大于几何可行上界）——D15.2 内核通道仍在且被 kernel 测试覆盖；**需 WP-K5 复核自愈目标半径与 WP-K4 预检估计的一致性**，在此之前不宣称自愈在产品层可用。

## D-028 WP-S8 A06 口径裁决（2026-12-06）
`volume_triangulates_consistently`（snapshot == STL 散度积分 == STEP 重解析，1e-6）在**默认弦高 0.05mm** 下物理不可达（实测 STL vs 报告 1.016e-3，B-spline/loft 尤甚）。
**裁决**：判据成立的口径 = **用户显式配置足够紧的弦高容差**（1e-5mm 时实测 2.056e-7 ≤1e-6）。这不是放宽标准，而是明确"体积一致性门的适用条件"：
1) A07 必须提供可配置弦高通道（已实现，内核 handle API 级）；
2) REPORT 必须如实披露"默认 0.05mm 下 STL 体积差 1.016e-3，1e-6 门需配置 1e-5mm"；
3) 契约/snapshot 中暴露该容差与报告值——**推迟到契约小 WP**（与 WP-S2 的 D17 snapshot 缺口同批），在此之前不宣称"默认交付即满足 1e-6"。

## D-029 WP-S9 扩范围 + P1 修法追认（2026-12-06）
- 追认 WP-S9 写范围扩大：`crates/aether-mcp/src/introspection.rs`、`tools.rs`（诚实审计/DFM 输出）、`crates/aether-lang/src/evaluator.rs` 轻量 hunk（体积字段生产）。
- **P1 修法追认**：撤销 `ERR_FILLET_BBOX_SHRINK`（bbox 内缩降为 WARN），改以**几何证据**判定（AST 请求半径 + 实测混合半径/全凸面跨度）；不可核验路径 → `UNKNOWN_FILLET_UNVERIFIED`。
- 覆盖声明：fit 检查只覆盖"可证明 `edges(convex)`"的集合，其它选择器只核半径并记 `radius_verified_span_unchecked`（不得宣称全面）。

## D-030 WP-K10 写范围追认 + STEP 复合实体缺陷处置（2026-12-06）
- 追认 WP-K10 写范围扩到 `crates/aether-kernel/src/healing.rs`、`tessellator.rs`（R09 解析壳表示所需的最小 hunk）。
- 独立审查抓出 P0：`step_io.rs` 写 `ORIENTED_CLOSED_SHELL('',#964,.F.)` **缺派生属性占位 `*`** → 本项目自己的 OCCT 导入器读回 `STATUS_ACCESS_VIOLATION`。已修为 `ORIENTED_CLOSED_SHELL('',*,#{},.F.)`，并新增**真实 STEP 重解析测试**（OCCT read_step 读回）。
- **教训入台账**："只数实体名 + 内存体积"不算 STEP 合规；今后所有 STEP 写出改动必须有"自己导入器读回不崩溃 + 体积正确"的测试。K10 的 resolved 收窄为"bbox 跨度级"（F05 OCCT 不变量未动）。

## D-031 WP-K5 范围/默认化追认（2026-12-06）
- 追认 WP-K5 最小写范围扩张：`aether-contracts` 快照加 D17 五字段（D-023 要求"进 snapshot"）+ assembly/render 各 1 行机械 init、`aether-lang/evaluator.rs`（D-023 点名丢弃点）、`wp_d1_mass_properties.rs` 2 处 lint（默认 occt 后才进 clippy 视野）。
- **产品默认 = OCCT** 追认（register M18）：`aether-app` 默认 features 含 occt；**库 crate 保持 opt-in**（kernel/lang/mcp 的默认仍是解析），契约 v3.4 附录已记录 D14 反转。
- D-023 接线完成：AutoKernel 不再丢 OCCT warning；snapshot 携 degraded/degraded_reason/accuracy。
- **H1 新增诚实话柄**（复审发现）：`aether_trigger_self_healing_loop` 对部分可行圆角反复报 "Applied 1 patch" 却只把 radius 20.0→20.000（`self_healing.rs:20-28` fallback==requested），审计仍 WARN → **在修复前不得对外宣称 S09 完全关闭**。列入 K5 follow-up。

## D-032 门禁三分构建口径（2026-12-06）
WP-K5 后 `cargo build -p aether-app` 默认即 OCCT，原"default vs --features occt"两构建失去意义（Gate-S v2 的 default 列实际测的是 OCCT）。
**新口径（gates.sh 已实现）**：
1) **default(occt)**：`cargo test --workspace`（产品默认，含 occt）→ 对照 W0 occt 台账 188 名不得丢失；
2) **analytic**：`cargo test -p aether-app -p aether-kernel -p aether-lang -p aether-mcp --no-default-features`（独立 target `target/analytic`）→ 对照 W0 default 台账 241 名不得丢失；
3) **occt crate 套件**：`cargo test -p aether-app -p aether-kernel -p aether-kernel-occt --features occt`。
测试一律 `RUST_TEST_THREADS=1`（OCCT 并发 flake 0xc0000005，10 跑 4 崩）。
Gate-S 需 gate-fix 改 driver 构建映射并重冻结 **v3 基线**（旧 v2 的 default 列不可用作 lie 对照）。

## D-033 WP-K7 契约 v3.5 只增不改授权（2026-12-06）
V3 §4.3 WP-K7 要求球/锥/环图元 + trait 方法 + 两后端实现，但 `GeometryKernelTrait` 在契约 crate。**授权**：`aether-contracts/src/lib.rs` 只增不改地加 `sphere_solid/cone_solid/torus_solid`（带默认 `Err(Unsupported)`）+ 必要 op 变体；`T15.0b_contract.md` 文末追加 Contract v3.5 附录；允许改两后端图元实现 + DSL 接线 + 新测试。受影响文件在 REPORT §4 全列。

## D-034 S 类 LIE 的最终测量口径（2026-12-06）
Gate-S v3（2026-12-06）实测：**解析构建 25 lie（其中 S 类 9）/ 产品默认构建 0 lie / OCCT 构建 0 lie**。
**裁决（最终口径）**：
1) **硬门 `S 类 lie = 0` 以"产品默认构建（shipped product）"为准** —— 当前已满足（default 0 / occt 0）；
2) 解析内核（library 模式，非产品默认）仍有 **9 条 S-lie**，必须**逐条披露**并映射到负责 WP（S2/S4/S7/S11 的解析侧残余），**不得声称已清零**；
3) PHASE16_REPORT 与 CAPABILITY_SCOPE 必须同时给出两组数（product-default / analytic），并说明"解析模式为库级非默认路径"；
4) 这 9 条作为 **X1/X2 的 not_covered 显式清单**，不得用"产品默认 0"掩盖。

## D-035 WP-D5 越界 additive 追认（2026-12-06）
- 追认 `crates/aether-kernel/src/auto_kernel.rs:279-305` 的 additive 改动（`read_step_occt` 固有方法路由）：D16 #20 trait 语义未动、仅新增导入权威路径；第三方 STEP 用解析器读会静默错体（实测 +19.8%）甚至 panic，因此该路由必要。
- 要求：非 occt 构建下 `aether_import_step` 必须**显式 refusal**（supported:false + reason）或拒收第三方文件，不得静默返回错体（审查 C1）。
- `read_step_occt` 为固有方法（非 trait 变更），契约 v4 时可考虑升格为 trait 语义（记录备查）。

## D-006 合并与基线纪律（2026-12-06）
- **任何改产品代码的合并都必须在 Gate-S baseline（WP0.2）产出之后**，保证 baseline 是"修复前"状态，是本轮唯一有效对照起点。
- 纯文档包（WP0.4 等）可先合并，但必须 `git diff --name-only` 证明只动文档。
- 合并后立刻跑 `tools/lead_gate/gates.sh <wave>`；红则回滚该合并。

## D-036 在途分支合并口径（2026-12-07）
WP-I2 / WP-D6 / WP-I7 三支在平台中断前已完成实现与证据包（REPORT + proven_red + Gate-S 草案 + case_change_record + raw 日志齐全），据此**先行合并**（`b659d03`/`86e688f`/`3f463bf`），独立审查（rev-d6/rev-i2/rev-i7）**并行后补**。
口径：**证据包完整性**是可合并前提，不是"审查已签字"；审查结论回来后：
- 若"可信/有条件可信且条件已满足"→ 台账记为已审；
- 若"不可信/有必修项"→ 在 master 上开小修 commit 修掉，再让同一审查代理复审；**不得回滚已合并分支除非产品代码有回归**（门禁 W6 是唯一回归判据）。
此口径同样适用于此前已合并但缺审查的 WP-K2/K4/K6/S8/S11（补审查 rev-bf1/rev-bf2）。

## D-037 WP-K8 证据缺口处置（2026-12-07）
`task/WP-K8` 分支已有 2399 行实现（契约追加 + occt nurbs FFI + kernel/lang 接线 + 两组测试），但**没有任何证据文件**（无 REPORT/proven_red/Gate-S 草案/case record）。
**裁决**：代码存在不等于可交付，K8 **不得合并**，退回原实现代理续跑补齐证据包（重跑两构建、真红基线、Gate-S 草案、五段 REPORT）；补不齐则按未完成记账，不允许用"代码已写"充数。

## D-038 剩余派单与并发上限（2026-12-07）
- 并行派 **WP-K9**（容差体系）与 **WP-I9**（B-Rep 网格 FEA），各自私有 target；**同机 cargo 并发上限 3**（门禁 1 + 实现 2），超限排队。
- **WP-I8**（齿轮/螺纹/螺旋）依赖 NURBS 曲面输入，等 K8 合并后再派，避免在未验证的 K8 代码上叠加返工。
- I9 若通用 B-Rep 四面体化不可行：允许"带证据的不可行结论 + 替代方案"（HANDOVER §6.3 第 3 条），但判据测试必须只覆盖真实支持形状，禁止代码里假装支持。

## D-039 X1 覆盖缺口口径（2026-12-07）
Gate-S v3 测量里，**产品默认（OCCT）构建只覆盖 7/63 register 条目**（123 个用例被映射到 analytic 构建），这会让 X1 的"负向对照台账 ≥ 覆盖条数"名不副实。
**裁决**：X1 前必须先修 `tools/gate_s/driver.py` 的 build 映射（凡产品能力类用例——K/D/I 类与已解禁的 S 类——在 default 构建下也必须有真实执行结果），再跑 `--full`；报告里同时给"per-build coverage"与"register 覆盖数"，两个数都要能对上台账。

## D-040 测试名台账口径勘误（Lead gate-fix，2026-12-07）
现象：W4b 之后门禁 `TESTNAME_MISSING_ANALYTIC_IN_ANALYTIC` 长期非 0（W4b=103、W6c=63），但测试其实全绿；W4b 起 `ALL_GATES=0` 一直未被注意（台账里"最近全绿"的说法与 `docs/evidence/waves/W4b/gates.summary` 不符，以文件为准）。
根因：W0 的「默认 241」是 `cargo test --workspace` 名字集合，其中 **63 条来自 `aether-kernel-occt`**（该 crate `default=["occt"]`），在 analytic（`--no-default-features`）构建里按定义不可能运行。硬要求"241 名必须出现在 analytic"是错的。
**裁决（可判定口径）**：`241 − 63 = 178` = 交接文档 §6.3 第 6 条的「既有 178 测试名一个不少」。新增三份台账：
- `docs/evidence/waves/W0/test_names_analytic_baseline.txt`（178）：必须全部出现在 analytic 构建；
- `docs/evidence/waves/W0/test_names_occt_crate_w0.txt`（63）：必须全部出现在产品默认(occt) 构建；
- `docs/evidence/waves/W0/test_names_occt.txt`（188）：必须全部出现在产品默认(occt) 构建。
推导证据：`cargo test -p aether-kernel-occt --features occt -- --list` = 93 名，W0 241 中不在 analytic 的 63 名全部落在其中（差集空）。未扣 63 的 241→analytic 差集只作诊断输出。详见 `docs/evidence/waves/W0/BASELINE.md` 勘误节。

## D-041 门禁历史诚实性更正（2026-12-07）
`LEAD_LEDGER.md` 早前"门禁现状（最近一次全绿 @ 3e489d2 前后）"与事实不符：`W3/W4/W4b/W5` 的 `gates.summary` 均为 `ALL_GATES=0`（W4b 有 `TEST_OCCT_CRATES=101`、`TESTNAME_MISSING_ANALYTIC_IN_ANALYTIC=103`）。**最后一次真正全绿是 W2b**（`TESTNAME_MISSING_DEFAULT=0 / MISSING_OCCT=0 / ALL_GATES=1`）。
本轮已把 W6 红（D6 fixture CRLF、occt 测试未门控、gates.sh 无 tee）与台账口径（D-040）修完，以 W6c/W6d 重建"全绿"记录；今后门禁结论一律以 `docs/evidence/waves/<wave>/gates.summary` 的 `ALL_GATES` 为准，不引用口头结论。

## D-042 WP-K8 合并与审查口径（2026-12-07）
WP-K8（NURBS 控制网）证据包补齐后合并（merge `8a4528e`，分支 tip `9edb1d0`；契约 v3.6 §D19 纯追加 99 行，已有 D 条目未动）。实现者修前在 `3f463bf` 上采真红（编译失败 exit 101），两构建判据绿（平面片 rel 2e-16、有理球 rel 1.3e-13、NURBS 布尔透镜 rel 1.6e-9），并如实列出 not_covered（R22/周期/裁剪/多片拼接/退化节点/法向曲率通道/非 MSVC 平台桥）。
**追认**：K8 写范围包含 `crates/aether-kernel-occt/{build.rs,nurbs_ffi.cpp}`（直建 `Geom_BSplineSurface`，不新增 crate 依赖、Cargo.lock 不变）——属计划内"occt crate"scope；独立审查 rev-k8 在跑。

## D-043 审查必修项的返工归属（2026-12-07）
- **WP-I2**（rev-i2，有条件可信）：B1 `attach_ap242_pmi` 实体 id 错位（`#336` 悬空引用、回读公差带 0.0）→ 退回 wp-i2 修 + 加"引用完整性 / 写-读回"测试；B2 证据 raw 日志未入库 → 重新采集入库。B3–B5 建议一并处理。
- **WP-S8**（rev-bf2，有条件可信）：B1 产品交付通道回归（s07b loft：`snapshot` 604 tri/116,662 mm³ vs `/api/export/stl` 20 tri/128,640 mm³，+10.38%）→ 根因指向 WP-K11 `delivery_tessellation` 复用过期 stored mesh，退回 wp-k11 修（不得回退 K11 性能收益）+ 端到端产品通道回归测试；B2 B-spline 交付网格 304 条 boundary edge 非水密 → 修不了则带证据写 not_covered。
- **WP-D6 / WP-I7 / WP-S11**：审查已签（D6 可信 0 必修；I7 有条件可信 0 必修；S11 可信 0 必修），建议项按需在 X2 报告披露。
- 以上两处返工完成后需**复审**（由原审查代理复审，或 Lead 指定新无记忆代理），复审通过才算该 WP 收口。

## D-044 WP-I9 合并与范围追认（2026-12-07）
WP-I9（B-Rep 网格 FEA，新 crate `crates/aether-fea`）交付并合并（merge `84c0387`，分支 tip `e9a3b90`，26 文件 +7008 行）。
- **判据**：`tet_mesh_converges_on_cantilever` 通过——4 级网格端部挠度 0.187460→0.189752→0.189890→0.190411 mm，相对 Euler-Bernoulli 闭式解（测试内独立算 I=bh³/12、δ=PL³/3EI=0.190476…）误差 1.58e-2→3.80e-3→3.08e-3→**3.41e-4**（判据 <5%），单调收敛；网格体积守恒最差 4.7e-14，负/零体积四面体 0。
- **诚实披露（已写入 REPORT §4）**：判据用 10 节点二次四面体；4 节点常应变元同网格明显偏刚（0.09685 vs 0.18975），已公开对照，未冒充；not_covered 6 项（一般非棱柱/曲面四面体化=显式 UnsupportedGeometry、无自适应局部加密、仅线性小变形静力、无产品通道、曲面件体积参考为 faceting 体积、常应变元应力精度差）。
- **追认最小侵入**：根 `Cargo.toml` 加 members + `[profile.dev.package.aether-fea] opt-level=2`（同 T9.3 先例，37k 自由度 PCG 需要）；`Cargo.lock` 仅新增本 crate。
- **裁决：不追加产品接线 WP**。I9 计划 scope 就是"新 crate"，本轮不把 FEA 接进 MCP/app；因此 Gate-S 的 6 条 FEA 用例保持 DRAFT/blocked_on，**不得**计入 X1 的 lie/覆盖统计，但必须在 X1/X2 报告与能力声明里如实披露"FEA 为库级能力、无产品通道"。

## D-045 冻结语料的改动授权（WP-X1，2026-12-07）
D-039 要求 X1 修产品默认构建的覆盖缺口、并安装各 WP 的 Gate-S 草案。**授权**（仅 WP-X1，且仅 additive/修正性改动）：
1) 允许扩展 case schema（如 `also_builds`）与 `tools/gate_s/**`，但必须向后兼容、加自测；
2) 允许给既有用例加构建展开字段、修用例自身 bug（断言写错），**必须**逐条写 `docs/evidence/gate_s/case_change_records/*.json`（原断言/新断言/依据/批准人="Lead (D-039/D-045)"）；
3) 允许新增用例（来自 D6/I2/I7/K8/K9/I9 草案）——**只许新增，不许删**；新用例必须能在产品默认构建执行，否则标 blocked 并说明；
4) **禁止**把 lie 改判、禁止放宽断言、禁止用"构建语义差异"掩盖产品缺陷（build-semantics 分类必须逐条给证据：同一请求在两构建的实际输出差异）。

## D-046 多体（multi-root）工作区语义裁决（2026-12-07）
背景：S11 的两条 S 类 case（`C-SILENT-unused_solid_dropped`、`C-AUDIT-S11-two-let`）要求两个独立 root 的体积=1000+8000=9000，而 A-S10（`s10a_multibody.aether`：两个 40³ 独立 box）冻结期望 64000——后者恰好是"只算最后一个、静默丢前一个"缺陷被记录成期望。
**裁决**：按 S11 缺陷定义真修多体语义（方案 A）：
1) 求值器对未被消费的 root body 追加 **workspace 聚合快照**（volume=各 root 之和、watertight=全 root 水密），evaluate 结果带 `degraded:true` + 明确 reason（"multi-body aggregate; single handle does not represent a compound"），不得静默；单 root 路径逐字节不变；
2) A-S10-default/A-S10-occt 的期望 `64000 → 128000` 属**修正被 bug 冻结的期望**，由 WP-X1 按 D-045 写 case_change_record（批准人 Lead (D-046)），不属于放宽断言；
3) 契约如需新字段/附录，只增不改；
4) 责任：产品实现 = WP-SLIE 返工代理；语料期望更新 + 两构建复跑 = WP-X1；最终 S-lie 归零以修复后 Gate-S 实测为准。

## D-047 WP-SLIE 的 S15/S02 政策授权与 S16 处置追认（2026-12-07）
Gate-S 真实覆盖（D-039）暴露产品默认 6 条 S 类 lie 后，Lead 授权 WP-SLIE 返工。**追认其三条政策选择**：
1. **S15（huge_dim / tiny_dim）**：产品端对超出声明包络（边长 ~100 m 上限，约为语料最大尺寸的 ~45×）或非正体积的请求**显式 422 拒绝**并给原因、清理 stale snapshot——不再返回"成功但无意义"的实体。包络数值是产品声明值，写入契约 v3.8 D21 附记与 WP-SLIE REPORT。
2. **S02（comments_only）**：无几何管线的空/纯注释程序**显式拒绝**（"no geometry pipeline"），不再返回 200 + 0 快照。
3. **S11（unused_solid_dropped / two-let）**：按 D-046 做**多体聚合快照 + degraded 披露**；导出/单句柄测量仍只服务最后一个 body，报告层不产生 compound handle，已如实披露。
4. **S16（fillet-truncate）**：产品默认实测 16/16 凸边全部圆角、honesty=exact、无截断 → 属 **build-semantics/case-bug**（旧 case 为解析侧 12/次上限设计），不修产品代码；由 WP-X1 记 case_change_record 改判，产品默认不计 S-lie。
以上均由独立审查 rev-slie 复核（PASS，0 必修，`8218109`）。
