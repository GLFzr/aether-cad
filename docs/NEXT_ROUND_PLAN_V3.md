# 下一轮执行计划 v3：给 AI 代理的派单手册

> **这份文件和 v1/v2 的区别**：v1/v2 是"给人看的日历计划"（要不要 3 周、先做哪几件）。v3 是**给代理看的派单手册**——
> 不写天数，只写：**有哪些工作包（WP）、每个包的完成判据、代理必须守什么规矩、下一个代理现在领哪一个**。
> 整份计划由 AI 代理执行，Lead 只负责派单、合并、跑门禁、写结论。
> **替代关系**：`NEXT_ROUND_PLAN.md`（v1，已废）、`NEXT_ROUND_PLAN_V2.md`（v2，保留其策略分析与复核数字，不再作为派单依据）。
> **依据**：`docs/evidence/plan_audit/` 五份文件（覆盖 27.0% / 可行性 1.6× / 工业 51.2% / v2 复核 54.7% / Gate-S 规格）。

---

## 0. 先说清楚三件事（否则代理会做错方向）

1. **目标不是"做完清单"，是过门禁**：每个 WP 的完成判据写在 §4 表里，**判据不过 = 没完成**，代理自己的总结不算数。
2. **全量纳入，分档排序**：不因为"大"而删任何一条（NURBS、容差体系、钣金、齿轮、FEA、装配树全部在册，见 §4 档 3）。
   档位只决定**先后**，不决定**做不做**。当前对外只声称档 1 能力（§2.3），档 2/3 解禁时改措辞。
3. **诚实是硬约束**：任何"做不到"必须变成显式错误或显式降级标签；**返回成功但结果错（LIE）= 本轮直接判不通过**。
   任何"我修好了"必须附 **proven-red**（修复前该用例是红的）。

---

## 1. 口径（复核定稿，不许改）

| 指标 | 定义 | 现状 | 本轮目标 |
|---|---|---|---|
| `fixed_ratio` | 真修好 / 在范围内条目 | 17/53 | 越高越好（不承诺具体值，按 Gate-S 实测报） |
| `resolved_ratio` | 修好 **或** 显式拒绝（仅 S/A/R/D） / 在范围内 | 30/53 | **≥90%** |
| `lie_count` | 返回成功但错的条数 | 未测（预期 20+） | **S 类 = 0**（硬门，一票否决） |
| `must_attained` | 工业 must 项达成 / 35 | 16/35（上限 29/35 受 R09/R21/R22/R24 锁死） | **≥31/35**（需做完 WP-I2 与 WP-I1） |
| `weighted` | 工业加权 / 171 | 96.5/171 | **≥75%**（85% 需档 3 的 NURBS/容差，见 §2.2） |

**报数规则（写进每份报告）**：`fixed` / `resolved` / `not_covered` 三个数必须同时出现；只报 `resolved` 说成"修好了"视为报告作废。

---

## 2. 范围：全量纳入 + 分档

### 2.1 档位划分

| 档 | 含义 | 包含的 WP |
|---|---|---|
| **档 1** | 本轮必须：信任、内核真 B-Rep、交付核心 | WP0.*、WP-S*、WP-K1–K7、WP-K11、WP-D1–D5、WP-X* |
| **档 2** | 紧接着：工业化能力（TNP/公差/性能/标准件/设计表） | WP-I1、WP-I2、WP-I4、WP-I6、WP-I10、WP-K10 |
| **档 3** | 长期：换内核级能力 | WP-K8（NURBS 输入）、WP-K9（容差体系）、WP-I3、WP-I5、WP-I7、WP-I8、WP-I9、WP-D6 |

### 2.2 为什么档 3 不能承诺"本轮做完"
`INDUSTRIAL_BAR.md` 的算术：加权 85% 需 145.4/171 分，其中 NURBS（R21/R22）、全局容差（R24）、抽壳解析（R09）合计 **6–10 人月**。
这不是排期问题，是内核工程量的物理下限。所以：**档 3 全在册、有 WP、有判据，但不进入本轮"完成"的对外声明。**

### 2.3 范围声明（临时版 → 必须写进 README）

> AETHER-CAD 当前是**参数化解析单件建模 + 可自校验 STEP 导出**工具：对无自由曲面的棱柱/回转件可把体积/质心算到闭式解级，并导出可复现 STEP。
> 它不是装配设计、工程图或 NURBS 曲面工具，交付前需人工核验。

**解禁路线（用户要求"后续一定优化掉"）**：每条排除项必须有 `解禁条件 + 对应 WP + 措辞变更时点`：

| 排除项 | 解禁条件 | WP | 措辞何时改 |
|---|---|---|---|
| NURBS/自由曲面 | WP-K8 + WP-K9 完成且 Gate-S 有 NURBS 用例通过 | K8/K9 | 两条都绿 |
| 钣金 | WP-I7 完成（折弯/K 因子/展开图 + 图纸） | I7 | 展开图 DXF 有 DIMENSION |
| 齿轮/螺纹 | WP-I8 + 曲面内核可用 | I8 | 渐开线体积对闭式解 1e-6 |
| B-Rep 网格 FEA | WP-I9（网格生成 + 求解器） | I9 | 与解析算例交叉验证 |
| 装配树/机构 | WP-I3（DOF + 求解器）+ WP-D2 | I3 | 3 件以上 DOF 收敛 |
| 桌面壳/前端交付 | WP-I5 | I5 | 有安装包 + 离线可用 |
| 标准件库 | WP-I6 | I6 | ≥50 件可装配 |
| 布尔链 0.03% 偏差 | WP-K11（N 元布尔）+ 容差体系 | K11/K9 | 多特征链 ≤0.005% |

---

## 3. 每个 WP 必须交的"四件套"（缺一不可，缺一即未完成）

| # | 交付物 | 位置 | 判据 |
|---|---|---|---|
| 1 | **代码/文档改动** | 限定在该 WP 的 write scope | `git diff` 不越界 |
| 2 | **测试**：单元 + 集成 | `crates/**/tests/` 或模块内 | `cargo test -j 1 -p <crate>` 全绿；**新增测试数 ≥ 该 WP 的覆盖 K 数** |
| 3 | **proven-red 记录** | `docs/evidence/waves/<WP>/proven_red.json` | 在**修复前 commit** 上跑该测试 → 红；记录 commit sha + 退出码 + 输出摘要 |
| 4 | **Gate-S 用例 + 报告** | `cases/<WP>_*.json` + `docs/evidence/waves/<WP>/REPORT.md` | 用 §5 的 Gate-S schema；报告含 `fixed/resolved/not_covered` 三个数 |

**REPORT.md 模板（五段，不许扩写无关内容）**：

```
# <WP id> 报告
## 1. 做了什么（逐条对应 §4 的动作编号）
## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论 通过|不通过|部分）
## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）
## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）
## 5. 未解决 / 风险 / 需要 Lead 决策的点（没有就写"无"）
```

---

## 4. 全量工作包（46 个）

> 列说明：**前置** = 必须已完成的 WP；**完成判据** = 机器可判的断言（测试名或 Gate-S 字段）；**scope** = 允许改写的路径。
> 所有 WP 默认**只读**产品代码以外的区域；写范围外的改动一律拒绝合并。

### 4.1 WP0：决策与基础设施（Lead 或授权代理）

| WP | 目标 | 前置 | 动作 | 完成判据 | scope |
|---|---|---|---|---|---|
| **WP0.1** | 契约勘误 v3 | — | ①`EdgeParallel` 对非直线边返 `Ok(false)`、零长度仍 `Err`（D7.7 修订）；②`AutoKernel` 只读诊断访问器（D10 澄清）；③**新增 D17 表示诚实**：结果必须带 `representation / degraded / degraded_reason / accuracy / schema` 五字段 | `T15.0b_contract.md` 有 v3 段落；每条款有对应测试名 | `docs/evidence/T15.0b_contract.md` |
| **WP0.2** | **Gate-S 仪器** | — | ①`tools/gate_s/run.py`（fast/full 两档）；②13 类原子断言 + **扩展到 20 类**（新增 degraded/error_text/angle/edge_count/mass/inertia/bom/interference/distance/drawing_dim/handle_count/channel）；③proven-red 采集器；④在 `HEAD` 上跑 baseline → `report_baseline.json` | `python tools/gate_s/run.py --fast` 产出 JSON 且 `lie_count` 有具体数；`report_baseline.json` 入仓 | `tools/gate_s/**`、`docs/evidence/gate_s/**` |
| **WP0.3** | STEP schema 全量收口（含 AP242） | WP0.1 | **两条都做**：① 先做 A 路线（bundle 带 `schema` 字段 + 文档写明 OCCT 路径 AP214），保证任何情况下不造假；② 再做 B 路线 spike：fork/vendor `cadrum`，在 ffi 设 `write.step.schema=AP242DIS`，两构建都出 AP242 并过导出往返门 | A：`bundle_reports_schema` 绿；B：`both_backends_ap242_and_roundtrip` 绿且文件里是 `ADVANCED_FACE` 而非只有 `FACE_SURFACE`；若 B 失败则保留 A 并在 REPORT §5 写"为什么没成" | `crates/aether-kernel-occt/src/io.rs`、`Cargo.toml`、vendor |
| **WP0.4** | 范围声明 + 解禁台账 | — | ①README 写 §2.3 声明；②建 `docs/CAPABILITY_SCOPE.md`，含 §2.3 的解禁表（每条：条件/WP/措辞时点） | `docs/CAPABILITY_SCOPE.md` 存在且 8 条排除各有解禁行 | `README.md`、`docs/CAPABILITY_SCOPE.md` |

### 4.2 WP-S：信任（S/A/D 类缺陷）

| WP | 目标 | 前置 | 动作 | 完成判据 | scope |
|---|---|---|---|---|---|
| **WP-S1** | 状态码与状态诚实（S01–S04） | WP0.2 | 导出端点空载荷/失败 → 非 2xx + 原因；`/api/evaluate` 失败非 200 且清 stale；**不动 `/api/mcp` 的 JSON-RPC 惯例** | `export_igs_empty_payload_is_error`、`evaluate_failure_is_not_200`、`stale_snapshot_not_exportable`（三条 proven-red） | `crates/aether-app/src/server.rs` |
| **WP-S2** | 表示诚实（S05/S06/S09/S10/S16） | WP0.1 | 圆角降级报真实半径；凹边 no-op → `Err`；`truncate(12)` → `Err`；假特征拒绝；`FACETED_BREP` 必须 `degraded:true` + 原因 | `fillet_fallback_reports_actual_radius`、`concave_fillet_noop_is_error`、`fake_feature_is_rejected`、`faceted_step_marks_degraded` | `crates/aether-kernel/src/{exact_features,healing}.rs`、`crates/aether-lang/src/evaluator.rs` |
| **WP-S3** | 凸性标签（A02/M24 的假阳性部分） | — | 定位 `brep.rs:845` 判据在布尔后的符号翻转；修后加"盒+孔"回归；**期望值按 `盒 12 + 孔口 2 圈` 定义口径**（不是直接写 12） | `box_with_hole_convex_edge_count_matches_analytic`、`two_backends_convexity_agree` | `crates/aether-kernel/src/brep.rs`、`crates/aether-kernel-occt/src/topology.rs` |
| **WP-S4** | 几何不变量（S09/A01/A03） | WP-S3 | 层放在**求值器**（不是 occt-only 模块）；**上下界都要**：实测半径/体积减少量必须等于请求值；只有可证明全凸才启用体积不变量 | `R40_fillet_is_error_not_silent_shrink`、`chamfer_volume_change_sign_is_correct`、`invariant_does_not_kill_concave_fillet` | `crates/aether-lang/src/evaluator.rs`、`crates/aether-kernel/src/exact_features.rs` |
| **WP-S5** | 拔模 √2（A01） | — | 顶点沿对角线内缩 → 改成按面法向；`draft=0` 路径保持 | `draft_1p5_measured_1p5`（壁角 + 体积双验）、`draft_2_measured_2` | `crates/aether-kernel/src/exact_features.rs`、`crates/aether-lang/src/evaluator.rs` |
| **WP-S6** | 参数校验（S07/S08/S14） | — | `pattern`/`linear_pattern` 夹取 → `Err`；负尺寸 → `Err`；`thread="M8"` → `Err` + 替代路径提示；rollback 越界、`chamfer safe_d` | `pattern_count_over_32_is_error`、`negative_dimension_is_error`、`thread_is_rejected_with_hint` | `crates/aether-lang/src/evaluator.rs`、`crates/aether-kernel/src/primitives.rs` |
| **WP-S7** | 空件/零间隙/退化拒绝（S02/S15） | WP-S1 | 空实体、零间隙求交、退化边 → `Err`；不导出 1,801 B 的"合法"STEP | `zero_gap_intersect_exports_nothing`、`empty_solid_never_exports` | `crates/aether-kernel/src/exact_boolean.rs`、`crates/aether-kernel/src/step_io.rs` |
| **WP-S8** | 交付一致性门（A06/A07/A08） | WP-S2 | `snapshot.volume == STL 散度积分 == STEP 重解析`（1e-6）；面 `surface_kind` 与几何一致；弦高容差可配置并有默认值 | `volume_triangulates_consistently`、`step_roundtrip_rel_error_below_1e6`、`facet_tolerance_is_reported` | `crates/aether-kernel/src/{exact_tessellator,step_io}.rs` |
| **WP-S9** | 审计/DFM/volume 字段诚实（S12/S13） | WP-S4 | `audit_geometry_health` 复用不变量（−52% 必须报）；`volume_before/after/delta` 自洽；DFM 假阳性（环槽工具体）清零 | `health_audit_flags_52pct_shrink`、`counterbore_volume_fields_agree`、`dfm_no_false_positive_on_groove_tool` | `crates/aether-mcp/src/honesty.rs`、`crates/aether-assembly/src/dfm.rs` |
| **WP-S10** | 反编译 lossy（A09） | — | 重建误差 >0.1% → `lossy:true` + 实际误差（mm³/%）；重名参数 → `Err` | `decompile_reports_lossy_with_error`、`duplicate_param_name_is_error` | `crates/aether-decompiler/**` |
| **WP-S11** | 多连通体写出（S11/M02） | WP-S4 | 并查集算连通分量 → 每体一个 `MANIFOLD_SOLID_BREP`（或复用 `compile_assembly_to_stp_string`）；数据模型加 shell 分区 | `disjoint_union_of_2_has_2_shells`、`shell_count_equals_solid_count` | `crates/aether-kernel/src/{brep,step_io}.rs` |
| **WP-S12** | STEP schema/元数据（D01/D04/M26 的一半） | WP0.3 | schema 字段进 bundle；`FILE_NAME/PRODUCT` 用 `part_name`；IGES 实体写出（非空） | `bundle_reports_schema`、`step_product_name_is_part_name`、`iges_entity_written` | `crates/aether-kernel/src/step_io.rs`、`crates/aether-kernel-occt/src/io.rs` |
| **WP-S13** | 文档与自述数字（D02/D03） | — | §12b 7 条勘误落正文；**自述数字 CI 自动生成**（禁止手写数字） | `docs_consistency_gate`（脚本比对文档数字与实测 JSON） | `docs/**`、`tools/docs_gate/**` |

### 4.3 WP-K：内核与 OCCT

| WP | 目标 | 前置 | 动作 | 完成判据 | scope |
|---|---|---|---|---|---|
| **WP-K1** | 选择器语义（A10/R05 的一半） | WP0.1、WP-S3 | `EdgeParallel` 按勘误修；与解析后端行为对齐；`NormalParallel` 同规则 | `edge_parallel_matches_analytic_backend`、`degenerate_edge_still_errs` | `crates/aether-kernel-occt/src/selector.rs`、`crates/aether-kernel/src/selector.rs` |
| **WP-K2** | DSL 局部选择（B5 真正的解） | WP-K1 | 暴露 `within_sphere`/`within_box`/`normal_parallel`（契约已有、OCCT 已实现，只差 parser+evaluator） | `within_sphere_narrows_to_8_edges`、`local_selector_is_available_in_dsl` | `crates/aether-lang/src/parser.rs`、`evaluator.rs` |
| **WP-K3** | OCCT 生命周期/预算（R02/R03/R04） | WP-S1 | 桥接句柄收敛；请求级 wall-clock 预算；失败返回**部分结果 + 错误** | `no_handle_growth_after_20_bridges`、`timeout_returns_partial_and_error` | `crates/aether-kernel/src/auto_kernel.rs` |
| **WP-K4** | 圆角可行性预检（B5c） | WP-K1 | 解析侧 `estimate_max_safe_fillet_radius` 逻辑搬到 OCCT；逐边预检；超限边剔除并**列边号 + 建议半径** | `occt_fillet_failure_lists_edges_and_suggests_radius` | `crates/aether-kernel-occt/src/features.rs` |
| **WP-K5** | **OCCT 默认化 + 6 通道**（M17/M18） | WP-K1,K2,K3,S12 | 默认 feature 含 occt；`AutoKernel` 运行时选路；IGES/HLR/剖面/连续性/曲率/SDF 走只读解析句柄；**241 默认测试逐条重基线且每条写理由** | `default_build_manifold_step_for_fillet`、`six_channels_available_in_occt_mode`、`baseline_changes_ledger_complete` | `crates/aether-app/Cargo.toml`、`crates/aether-kernel/src/auto_kernel.rs`、`crates/aether-mcp/src/*` |
| **WP-K6** | 变换（M11 子集） | — | DSL `translate/rotate/scale`；rotate/scale 加 2 个 trait 方法（两后端实现） | `translate_then_measure_is_exact`、`rotate_preserves_volume`、`scale_sets_bbox` | `crates/aether-lang/**`、`crates/aether-kernel/src/tessellator.rs`、`crates/aether-kernel-occt/src/lib.rs` |
| **WP-K7** | 曲面图元（R21 的一半） | WP-K5 | `sphere/cone/torus` 图元 + trait 方法 + 两后端实现 + 导数/法向 | `sphere_volume_matches_closed_form`、`cone_torus_step_is_analytic` | 契约 + 两后端 |
| **WP-K8** | NURBS 控制网输入（档 3） | WP-K7 | 控制点 → `Geom_BSplineSurface`；NURBS-NURBS 布尔走 OCCT | `nurbs_patch_volume_matches_reference` | 契约 + occt crate |
| **WP-K9** | 全局容差体系（档 3） | WP-K8 | 每实体/边容差、传播、缝合/修复 | `tolerance_propagates_through_boolean` | 内核 |
| **WP-K10** | 抽壳解析 B-Rep（R09，档 2） | WP-S11 | `exact_brep` 继承补 shell；带孔抽壳不退化 | `shell_with_holes_step_is_manifold` | `crates/aether-kernel/src/exact_features.rs` |
| **WP-K11** | N 元布尔 + 性能（M20） | WP-S4 | 同轴多孔一次切；48 孔 ≤2 s、29 步 ≤2 s、`/api/evaluate` ≤5 MB | `forty_eight_holes_under_2s`、`evaluate_response_under_5mb` | 内核 + server |

### 4.4 WP-D：交付

| WP | 目标 | 前置 | 动作 | 完成判据 | scope |
|---|---|---|---|---|---|
| **WP-D1** | 质量/惯量/密度（M07） | — | `ConstructiveStepSnapshot` + `mass_kg/density/inertia`（解析后端 `None`）+ MCP 工具 + snapshot 带出 | `box_100x80x50_density7850_mass_3p14kg`、`inertia_world_origin_consistent` | 契约 + mcp + server |
| **WP-D2** | 装配入口子集 + BOM（M01/M02 的一半） | WP-D1、WP-D3 | `part()`/`mate()` 四种约束；BOM（件号/数量/材料/质量）；**不含 DOF 求解器** | `three_part_assembly_bom_has_masses`、`unsatisfied_mate_reports_reason` | `crates/aether-lang/**`、`crates/aether-assembly/src/mates.rs` |
| **WP-D3** | 干涉窄相（M03） | WP-S8 | BVH + 三角形对求交；实体最小距离；修 mates.rs 判据 | `plate_overlap_1mm_detected`、`plate_overlap_50mm_detected`、`entity_distance_is_min_gap` | `crates/aether-assembly/src/mates.rs` |
| **WP-D4** | 2D 图纸闭环（M06/A11） | WP-K5 | 尺寸源定义（`@param`+草图约束）→ 尺寸/标题栏 → DXF → HLR 几何修复 → 剖视 | `drawing_dims_match_3d_1e6`、`dxf_has_dimension_and_text`、`hlr_curved_edge_correct`、`section_view_exists` | `crates/aether-kernel/src/hlr_drafting.rs`、`crates/aether-render/**` |
| **WP-D5** | STEP 导入 + 第三方基准（M04/M05/M27） | WP-K5 | `POST /api/import/stp` + MCP；必须走 OCCT `read_step` 回落；≥5 件 NIST/ABC 基准 + 体积/拓扑门 | `import_own_step_roundtrip_1e6`、`nist_benchmark_volume_within_tol`、`unreadable_import_is_explicit` | `crates/aether-kernel-occt/src/io.rs`、server、mcp |
| **WP-D6** | DXF/IGES 导入（档 2） | WP-D5 | 外部 DXF/IGES 读入 | `import_dxf_profile` | io 层 |

### 4.5 WP-I：工业化

| WP | 目标 | 前置 | 动作 | 完成判据 | scope |
|---|---|---|---|---|---|
| **WP-I1** | TNP（M08/R55，档 2） | WP-S11 | `PersistentId` 层（不改 `u64` 句柄语义）；重匹配；选择器重绑；82 件回归 | `persistent_ids_survive_param_change`、`selector_rebinds_after_rebuild` | 新模块 + selector |
| **WP-I2** | 公差/GD&T/PMI（M09/R56，档 2） | WP-D4 | 公差语义一等公民：参与 DFM/间隙/图纸/检验表；AP242 PMI 实体 | `tolerance_participates_in_dfm`、`step_pmi_entities_count` | 契约 + 内核 + 图纸 |
| **WP-I3** | 装配树/DOF/机构（档 3） | WP-D2 | 约束求解器、DOF 诊断、运动学 | `dof_solver_converges_3parts` | assembly crate |
| **WP-I4** | CI/ubuntu（M23） | — | ubuntu 实跑（需远端或本地容器）；OCCT Linux 资产验证 | `ci_ubuntu_green` | `.github/workflows/**` |
| **WP-I5** | 前端交付/桌面壳（档 3） | — | 安装包、离线资源 | `packaged_app_runs_offline` | apps/** |
| **WP-I6** | 标准件/型材库（档 2） | WP-D2 | ≥50 件可装配 | `standard_parts_catalog_50` | 新 crate |
| **WP-I7** | 钣金（档 3） | WP-K7、WP-D4 | 折弯/K 因子/展开/展开图 DXF | `sheetmetal_unfold_matches_closed_form` | assembly crate |
| **WP-I8** | 齿轮/螺纹/螺旋（档 3） | WP-K8 | 渐开线/螺旋真几何 | `involute_gear_volume_matches_closed_form` | 内核 |
| **WP-I9** | B-Rep 网格 FEA（档 3） | WP-K9 | 网格生成 + 求解器 | `tet_mesh_converges_on_cantilever` | 新 crate |
| **WP-I10** | 设计表/多配置（档 2） | WP-D1 | 设计表、参数扫描 API | `design_table_drives_5_configs` | 内核 + mcp |

### 4.6 WP-X：收尾

| WP | 目标 | 前置 | 动作 | 完成判据 | scope |
|---|---|---|---|---|---|
| **WP-X1** | Gate-S 全量报告 | 全部档 1 | `--full` 跑两构建；负向对照台账核对（≥ 覆盖 K 数）；出 `report_final.json` | `lie_count==0`（S 类）、`resolved_ratio` 写入报告、台账条目数 ≥ 覆盖条数 | gate_s |
| **WP-X2** | 能力声明重写 | WP-X1 | 按实测重写 README + `CAPABILITY_SCOPE.md`；解禁台账逐条更新状态 | 文档数字与 `report_final.json` 一致（WP-S13 的门） | docs |

---

## 5. 代理必须遵守的规矩（违反任一条 = 交付作废）

### 5.1 接单与开工
1. **一个代理只接一个 WP**。不跨包、不"顺手修"、不自行扩大 write scope。
2. 开工第一件事：`git log -1`、`git status` 确认基线干净；跑一次**该 WP 的失败用例**，确认它现在真的是红的（这就是 proven-red 的素材）。
3. 私有 `CARGO_TARGET_DIR`（`G:/newcad/target/<WP-id>`）；cargo 一律 `-j 1`；**同机最多 2 个 cargo 构建**，其余排队。
4. 输出先重定向文件再读；禁止 `tee | tail`（SIGPIPE 截断曾把 32/188 误报成 14/325）。

### 5.2 不许做的事（硬红线）
1. **不放宽断言**、不删测试、不改容差、不跳过（skip/ignore）任何既有测试；要改期望值必须在 REPORT §4 写理由 + 证据。
2. **不改 Gate-S 基线**；确需改断言 → 写 `case_change_record`（原断言/新断言/依据），否则视为作弊。
3. **不碰契约**（`aether-contracts`、`T15.0b_contract.md`）除非 WP 就是 WP0.1；遇契约冲突**停下上报**，不要自行打补丁。
4. **不许把"拒绝"当"修好"**：M 类（能力缺失）必须真做出能力；S/A/R/D 类才能用显式拒绝消解。
5. **不许自行宣布完成**：报告写"完成判据自检"，由 Lead 跑门禁 + 独立审查代理签字后才算完成。

### 5.3 失败处置
- 同一判据连续 3 次修不过 → **停手**，写进 REPORT §5（现象/已试/判断/需要什么），交 Lead 决策；不许硬猜、不许改判据。
- 发现"判据本身写错了"→ 停手上报，不许自行降低判据。

### 5.4 汇报格式（给 Lead 的消息 ≤25 行）
```
WP: <id>  状态: 完成|阻塞|部分
完成判据: x/y 通过（未过的是哪条）
proven-red: n 条（commit sha）
新增测试: n 个；默认套件: x passed / y failed
Gate-S: 该 WP 用例 n 条，pass/refused/lie/unknown = a/b/c/d
改动面: 文件数、是否动契约、是否有既有断言变更（几条，理由）
需要 Lead 决策: 有|无（内容）
```

---

## 6. 下一个代理现在领什么（首批派单）

> **派单原则**：先派"互不依赖、写范围不重叠、能独立验证"的。WP0.2（Gate-S）必须**最先**，否则后面所有"完成"都无法举证。

| 顺序 | 代理 | 领的 WP | 为什么先派它 | 并行安全 |
|---|---|---|---|---|
| **第 0 号** | `gate-build` | **WP0.2 Gate-S 仪器** | 没有它，后面 46 个包的"完成"都是口头；且 baseline 必须在任何修复前跑 | 独占（先于所有人） |
| 第 1 号 | `agent-s1` | WP-S1 状态码 | 独立文件 `server.rs`，风险最低，收益最大（S 类 4 条） | ✅ |
| 第 2 号 | `agent-s5` | WP-S5 拔模 √2 | 纯算法、机制已定位、体积可闭式解验证 | ✅ |
| 第 3 号 | `agent-s6` | WP-S6 参数校验 | 纯校验、与别人不重叠 | ✅ |
| 第 4 号 | `agent-k6` | WP-K6 变换 | 新语法面，低风险，解锁后续建模 | ✅ |
| 第 5 号 | `agent-d1` | WP-D1 质量/惯量 | 契约增字段，机械但需一次列全 | ⚠️ 与 S1 都会碰契约，串行 |
| — | 其余 | 见 §7 依赖序 | 等前置完成 | — |

### 6.1 给第 0 号代理的任务书（可直接复制）

```
你是 gate-build。只做 WP0.2（Gate-S 仪器），做完即停，不做别的。
输入：docs/evidence/plan_audit/GATE_S_SPEC.md（规格）、docs/evidence/deep_test/{models,matrix.json,tools/}、
      docs/challenge_exam/{models,tools/}、docs/evidence/plan_audit/register.json。
动作：1) 按规格 §2 建 cases/（A 从 matrix.json 66 行生成、B 从 steps 脚本生成、C 手写 35 条）；
      2) 建 tools/gate_s/run.py（fast ≤6min / full ≤40min，两构建都跑）；
      3) 断言类型从 13 扩到规格 + §4 新增的 20 类；
      4) proven-red 采集器（给定 commit 跑指定用例并记录 exit code + 输出摘要）；
      5) 在 HEAD 上跑 baseline，出 docs/evidence/gate_s/report_baseline.json。
完成判据：python tools/gate_s/run.py --fast 能产出 JSON；report_baseline.json 里 lie_count 是一个具体数；
         拿 3 条已知 S 类（空载荷导出/求值失败/stale 快照）验证它们现在被标为 LIE。
红线：不改产品代码；不改既有测试；不使用 python3（本机只有 python）；不用 tee|tail。
交付：四件套里的 1/3/4（代码+用例+报告），REPORT.md 按模板五段。
```

### 6.2 给第 1–4 号代理的通用任务书骨架

```
你是 <agent-id>。只做 <WP>，做完即停。
先读：docs/NEXT_ROUND_PLAN_V3.md §3（四件套）、§5（规矩）、§4.<对应表> 的 <WP> 行。
开工：git log -1 确认基线 → 跑 <失败用例> 确认现在是红的 → 记入 proven_red.json。
动作：按 §4 该行的动作编号逐条做。
完成判据：§4 该行的判据全部变绿（逐条给命令+输出）。
红线：见 §5.2（不放宽断言/不改基线/不碰契约/不宣布完成）。
交付：四件套 + REPORT.md 五段 + 给 Lead 的 ≤25 行汇报。
```

---

## 7. 依赖序（谁解锁谁，不含时间）

```
WP0.2 (Gate-S)  ── 必须先于所有 "修好" 类 WP
WP0.1 (勘误)    ──► WP-S2, WP-K1
WP-S3 ──► WP-S4 ──► WP-S7, WP-S11, WP-K11
WP-S1 ──► WP-S7, WP-K3
WP-K1 ──► WP-K2 ──► WP-K4 ──► WP-K5
WP-K5 ──► WP-D4, WP-D5, WP-K7 ──► WP-K8 ──► WP-K9
WP-D1 ──► WP-D2 ──► WP-I3, WP-I6
WP-S8 ──► WP-D3 ──► WP-D2
WP-S11 ──► WP-K10, WP-I1
WP-D4 ──► WP-I2
全部档 1 ──► WP-X1 ──► WP-X2
```

**关键路径**：`WP0.2 → WP-S3 → WP-S4 → WP-K1 → WP-K5 → WP-D4 → WP-X1 → WP-X2`

---

## 8. Lead 的门禁（每 WP 合并前必跑，代理不许自己跑）

| 门 | 命令 | 通过条件 |
|---|---|---|
| 格式 | `cargo fmt --all -- --check` | exit 0 |
| 静态 | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | exit 0 |
| 默认套件 | `cargo test -j 1 --workspace` | **既有测试名一个不少**（用 WP0.2 的 test-name 台账核对） |
| occt 套件 | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | exit 0 |
| Gate-S fast | `python tools/gate_s/run.py --fast` | `lie_count` 不增加；该 WP 的用例 pass |
| proven-red | 台账核对 | 每条新修复都有红→绿记录 |

**外部门**：每波结束由一个**独立审查代理**（无历史记忆）做破坏性验证（回滚 hunk 看测试是否变红），15A 的 15 份审查抓出多条真缺陷，这一步不许省。

---

## 9. 这份计划自己的"完成"定义

本轮结束 **不等于** §4 全部 46 个 WP 做完，而是：

1. **档 1 全部 WP** 的完成判据全绿（Gate-S `report_final.json` 举证）；
2. `lie_count == 0`（S 类）；
3. `resolved_ratio` 与 `fixed_ratio` 都写入报告，附 `not_covered` 清单；
4. `CAPABILITY_SCOPE.md` 的解禁台账每条都有状态（已解禁/未解禁 + 原因）；
5. 工业 must 项 ≥31/35，加权 ≥75%（**加权 85% 属档 3，不在本轮声明内**）。

*本计划不含时间估计：执行由 AI 代理并行推进，完成由判据定义。任何"大概要几天"的问题，答案都是"看判据什么时候全绿"。*
