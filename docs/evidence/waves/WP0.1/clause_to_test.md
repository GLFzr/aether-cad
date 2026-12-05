# WP0.1 条款 → 测试名对照表（契约勘误 v3）

> 契约文本：`docs/evidence/T15.0b_contract.md` §`Contract v3`（2026-12-06）。
> 可执行形式：`crates/aether-contracts/src/contract_v3.rs`。
> 验证测试：`crates/aether-contracts/tests/contract_v3.rs`；命令 `cargo test -j 1 -p aether-contracts`。
> 本表 §1–§3 只列**本 WP 实际新增并已运行**的测试（13 个，全绿）。后续 WP 的验收测试单列在 §4，**不是**本 WP 的完成依据，且**目前全部未创建**。

## 1. D7.7（v3 修订）`EdgeParallel`

契约条款位置：`T15.0b_contract.md` → `### D7.7（v3 修订）`。

| 契约要求 | 测试名 | 钉住什么 | 状态 |
|---|---|---|---|
| 非直线边（圆弧/样条/缝边）→ `Ok(false)`，不是 `Err` | `edge_parallel_curved_edge_is_false_not_error` | 4 个夹角 + NaN 夹角输入下均 `Ok(false)`（曲线类别先于夹角判定） | PASS |
| 零长度/退化边仍 `Err`（不被修订波及） | `edge_parallel_degenerate_edge_still_errs` | `Degenerate` 在任意夹角下均 `Err(DegenerateEdge)` | PASS |
| 直线边保持双向容差语义；越界/非有限输入 `Err` | `edge_parallel_straight_edge_uses_bidirectional_tolerance` | 170°↔10° 归约、容差边界、`[0,90]`/`[0,180]` 越界 → `Err` | PASS |

可执行形式：`aether_contracts::contract_v3::edge_parallel::{EdgeStraightness, EdgeParallelContractError, evaluate_edge_parallel}`。

## 2. D10（v3 澄清）`AutoKernel` 只读诊断访问器

契约条款位置：`T15.0b_contract.md` → `### D10（v3 澄清）`。

| 契约要求 | 测试名 | 钉住什么 | 状态 |
|---|---|---|---|
| 不变式 1/4：只读、可重复、不分配 handle、不改归属、不追加日志 | `read_only_diagnostic_accessors_do_not_change_kernel_state` | `fallbacks()` 两次结果相等；`backend_of` 未知 handle → `None`；读取后 handle 表/日志/分配计数不变 | PASS |
| 不变式 2/3：闭包作用域；OCCT/未知句柄 → `None` 且闭包不执行 | `analytic_accessor_is_scoped_and_refuses_occt_handles` | Analytic 句柄闭包恰好执行 1 次；OCCT 与未知句柄闭包 0 次 | PASS |

可执行形式：`aether_contracts::contract_v3::diagnostics::KernelReadOnlyDiagnostics`（关联类型 `Backend` / `FallbackRecord` / `AnalyticSolid`；`aether-kernel` 中的真实实例化 = `BackendKind` / `FallbackRecord` / `BRepSolid`）。

## 3. D17（新增）表示诚实五字段

契约条款位置：`T15.0b_contract.md` → `### D17（新增）`。

| 契约要求 | 测试名 | 钉住什么 | 状态 |
|---|---|---|---|
| 规则 1：`degraded=true` → 非空白 `degraded_reason`；`degraded=false` → 必须 `None` | `representation_honesty_requires_reason_when_degraded` | 无原因/空白原因 → 违约；构造器拒绝空原因；合法原因保留实测值文案 | PASS |
| 规则 1 反面 | `representation_honesty_rejects_reason_without_degradation` | `degraded=false` 却有原因 → `ReasonWithoutDegradation` | PASS |
| 规则 2：`FACETED_BREP`/`UNKNOWN` 必须 `degraded=true` | `faceted_representation_must_be_marked_degraded` | 未标降级 → 违约；标注原因后通过 | PASS |
| 规则 3：`accuracy` 带单位并交叉校验 | `accuracy_kind_value_and_unit_are_cross_validated` | `Exact/Unknown` 无值且无量纲；`Approximate` 需有限非负值 + mm/percent；负数/NaN/缺单位/Exact 夹带数值全部拒 | PASS |
| 规则 3 的 Percent 上界：`0..=100` | `accuracy_percent_is_bounded_to_0_100` | `0`/`100` 通过；`100.000001`/`100.5`/`250` → `AccuracyPercentOutOfRange`；`Millimeter` 不受 100 上限 | PASS |
| 规则 4（文件半边）：`schema` 与文件实际 `FILE_SCHEMA` 一致 | `schema_must_match_step_file_schema` | AP214/AP242 分类；无文件声明、无 `FILE_SCHEMA`、声称≠实际 → 对应 `Err` | PASS |
| 规则 4（内存半边）：无文件时 `schema` 必须 `None` | `in_memory_result_must_not_claim_a_schema` | `schema=None` 通过（降级与否都通过）；`schema=Some(..)` 而无文件 → `SchemaClaimedWithoutFile`（`degraded=false` 与 `degraded=true` 都拒） | PASS |
| 五字段冻结：JSON 恒有 5 键（含 `null`）、键名固定、serde 往返 | `representation_honesty_json_carries_the_five_contract_fields` | `REPRESENTATION_HONESTY_FIELDS` 与序列化键集合相等；`degraded_reason`/`schema` 的 null 语义；round-trip 相等 | PASS |

可执行形式：`aether_contracts::contract_v3::honesty::{RepresentationHonesty, RepresentationKind, AccuracyContract, AccuracyUnit, AccuracyKind, StepSchema, HonestyViolation, step_file_schema, REPRESENTATION_HONESTY_FIELDS, SNAPSHOT_HONESTY_FIELD}`。

## 4. 后续 WP 的验收测试（本 WP 不实现、不运行；**下列名字全部尚未创建**）

> **状态口径**：本表只列 `docs/NEXT_ROUND_PLAN_V3.md` §4 **真实存在**的验收测试名，且明确标注"未创建（由后续 WP 提供）"。**不得**把本表当作"已登记测试"的证明。

| 条款 | 后续 WP（plan §4 位置） | plan 中真实存在的验收测试名 | 状态 |
|---|---|---|---|
| D7.7 实现对齐（两后端一致） | WP-K1（§4.3） | `edge_parallel_matches_analytic_backend`、`degenerate_edge_still_errs` | **未创建**（由 WP-K1 提供） |
| D10 访问器真实实现（`impl` + `with_analytic_solid`） | WP-K3（§4.3） | plan 未给该访问器的专用名；`no_handle_growth_after_20_bridges`、`timeout_returns_partial_and_error` 是 WP-K3 的其它判据 | **未创建**（由 WP-K3 提供） |
| D10 六通道接线 | WP-K5（§4.3，**6 通道**） | `six_channels_available_in_occt_mode`、`default_build_manifold_step_for_fillet`、`baseline_changes_ledger_complete` | **未创建**（由 WP-K5 提供） |
| D17 接入快照/导出（含 `FACETED_BREP` 标降级） | WP-S2 / WP-S12 / WP0.3 | `fillet_fallback_reports_actual_radius`、`faceted_step_marks_degraded`、`bundle_reports_schema` | **未创建**（由对应 WP 提供） |

**审计建议名（不是"已登记"，不得引用为测试台账项）**：`occt_mode_analytic_handle_exposes_brep_and_iges`、`occt_owned_handle_accessor_returns_none_and_channel_stays_501`、`five_channels_report_same_reason_shape` 只出现在 `docs/evidence/plan_audit/FEASIBILITY_AUDIT.md` §C5，**`NEXT_ROUND_PLAN_V3.md` 未收录、仓库中也不存在**；WP-K3/WP-K5 可自行采纳其思想，但不能当作已登记测试名。
