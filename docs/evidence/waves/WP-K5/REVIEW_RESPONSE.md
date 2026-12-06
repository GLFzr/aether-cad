# WP-K5 独立审查（`REVIEW.md`）处置回复

> 对象：`docs/evidence/waves/WP-K5/REVIEW.md`（独立审查代理，被审 tip `bf89ef3`）｜处置轮：follow-up（本分支后续三个提交：`7525ac4` H1、`d969ee3` flake 串行化、`1205c23` merge master、`286aa4a` 证据收口）
> 原则：**只做修复与订正，不改审查文档本身**；每条给出落点与可复跑证据。

## 审查项 → 处置

| 项 | 级别 | 审查结论 | 处置 | 落点 / 证据 |
|---|---|---|---|---|
| **H1** | 高（影响 S09） | `aether_trigger_self_healing_loop` 对"部分可行圆角"报 `Applied 1` 但什么都没修 = 新 no-op LIE；REPORT §5.5"产品级自愈仍不可达"与实测相反 | **已修**：`SelfHealingOrchestrator::apply_healing_patches_report()` 区分 applied / no-op（数值容差 `max(1e-9 mm, |requested|·1e-9)` + 源字节相同判定）；工具臂在"全部 no-op"时返回 `supported:false`/`status:"unsupported"` 并带 reason（reduced selection + 跳过边号），不改写源、幂等；payload 增 `noop_patches`/`warnings_before`/`warnings_after`。新增判据 `self_healing_noop_is_not_reported_as_applied`（红→绿）。REPORT §1.7 + §5.5 已订正（产品级自愈**可达**：`gold_04` 走"OCCT 预检 Err → 解析回退自愈"路径） | `crates/aether-mcp/src/self_healing.rs`、`crates/aether-mcp/src/tools.rs`（工具臂）、`crates/aether-mcp/tests/wp_k5_self_healing_noop.rs`；`raw/proven_red_self_healing_noop.log`（红，`patches_applied:1`）、`raw/after_fix_self_healing_noop.log`（绿） |
| **M1** | 中 | REPORT 4 处数字陈旧（IGES/HLR 字节、post 数、docs_gate 数字、Gate-S 草案条数） | **已订正**：IGES 2349 B / HLR SVG 2901 B；post 402→564（最终 tip）；docs 数字 default=568 / occt=327（`--list` 原始行数，去重 564/322）；Gate-S 草案 10 条（已由 gate-fix 并入 `tools/gate_s/cases/wp_k5_channels.json`） | `docs/evidence/waves/WP-K5/REPORT.md` §1.2/§1.5/§1.6/§2/§5.1/§5.2；`raw/post_change_test_names_default.txt`（564 名） |
| **M2** | 中 | `baseline_changes/ledger.jsonl` 7 行 evidence 仍写 "52 added" | **已订正**为最终口径：`0 disappeared / 162 added (10 from this WP + 44 occt-gated restored + 108 from other merged WPs)`；脚本复跑 PASS | `docs/evidence/baseline_changes/ledger.jsonl`（9 行 WP-K5，无 "52 added"）；`python docs/evidence/waves/WP-K5/verify_baseline_ledger.py` → PASS |
| **M3** | 中 | 契约 v3.4 附录点名 2 个**不存在**的测试（`partial_fillet_snapshot_is_degraded_in_snapshot`、`clean_fillet_snapshot_is_exact_brep`） | **已订正**为真实测试名：`partial_fillet_carries_a_degradation_warning`、`clean_fillet_snapshot_is_exact_brep_honesty`、`analytic_fillet_snapshot_is_degraded_faceted_with_measured_reason`、`analytic_self_healed_fillet_snapshot_keeps_the_warning`；全附录测试名已用脚本核对（`crates/**/*.rs` 内均存在） | `docs/evidence/T15.0b_contract.md`（v3.4 附录表格两行；正文仍只增不改） |
| **M4** | 中 | Gate-S 证据 `repo_head=67224f2`（中间提交），非最终 tip | **已更新**：在最终 tip 用 v3 三构建（analytic/default/occt）重跑 Gate-S fast；证据内 `repo_head = tested_source_commit = 1205c230…`。`total=157 pass=114 refused=8 LIE=25 unknown=10 (S-LIE=9)`；`default` 6/6 pass、`occt` 41 pass+4 refused+**0 LIE**、`analytic` 25 个既有 LIE；**10/10 WP-K5 用例 PASS** | `docs/evidence/waves/WP-K5/raw/gate_s_fast_final.json` / `.log`；旧证据 `raw/gate_s_fast_pinned_builds.json` 保留（审查 M4 引用仍有效，作为历史 A/B 观测） |
| **B1** | 阻塞（审查） | 默认化后 Gate-S "两构建"语义塌缩，`gates.sh:65` 不改则冻结语料静默改测 OCCT | **已由 Lead/gate-fix 解决**（Gate-S v3 三构建：`analytic`=`--no-default-features`、`default`/`occt`=产品 OCCT 构建；与本包 `case_change_record_wp_k5.json` 的建议一致且更清晰）。本包未改 `tools/gate_s/**` | `tools/gate_s/run.py` / `driver.py`（v3，c8d1e3f）；`case_change_record_wp_k5.json` 的 `resolution` 记录了最终测量 |
| **B2** | 阻塞（审查） | OCCT 并发 flake 打中默认门禁（`auto_kernel` 测试二进制 10 跑 4 崩，`STATUS_HEAP_CORRUPTION`） | **已修**：`aether-kernel-occt` 增 `OcctProcessGuard`（进程级互斥 + 线程级可重入深度），所有 OCCT 入口（`with_solid`/`with_two_solids`/`insert_new`/`release_handle`/基础体构造/`read_step`）取锁；raw-`Solid` 单测同样取锁。OCCT 本身非线程安全，契约只承诺 `OcctKernel: Send + Sync`；产品单线程，仅消除竞态。**压测**：`auto_kernel` 10/10 绿（修前 1/3 崩）、整套 occt 门禁 2/2 绿 | `crates/aether-kernel-occt/src/{lib,primitives,io,features,metrics}.rs`；证据见 `raw/occt_gate_after.log`、REPORT §4.1 |
| **L1–L4** | 低 | "逐字节"实为 CRLF→LF；草案 9 vs 10；v3.3/v3.4 附录编号；WARN 文案 | L2 已随 M1 订正（10 条）；L4 的 warning 文案由 WP-K4 生成（本包未改其文案，只保证透传与快照一致）；L1/L3 为措辞级事项，留待 Lead 决定是否单开文档小修（本包不再扩范围） | — |

## 复跑（follow-up 最终 tip）

```
cargo test -j 1 --workspace                                    # 568 passed / 0 failed
cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt
                                                               # 327 passed / 0 failed
cargo test -j 1 -p aether-mcp --features occt                  # 56 passed / 0 failed
cargo test -j 1 -p aether-lang                                 # 45 passed / 0 failed
cargo test -j 1 -p aether-mcp --features occt --test wp_k5_self_healing_noop   # 1 passed
cargo fmt --all -- --check                                     # exit 0
cargo clippy -j 2 --workspace --all-targets -- -D warnings     # exit 0
python docs/evidence/waves/WP-K5/verify_baseline_ledger.py      # PASS (pre=402 post=564 disappeared=0 changed=8)
```
