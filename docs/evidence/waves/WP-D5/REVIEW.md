# WP-D5 独立审查报告 — STEP 导入 + 第三方基准（M04/M05/M27）

> 审查代理：`rev-d5`（无项目历史记忆，不认识作者）
> 对象：分支 `task/WP-D5`，worktree `G:/newcad/.worktrees/WP-D5`，tip `189ca58`，
> 声明基线 `c85be59`（`git merge-base HEAD master = c85be59`）。审查时 master 已前进到 `b2cd361`；
> 本审查按任务书以分支与 `c85be59` 的 36 文件差集为准（`git diff master...HEAD --stat` 仍为 36 文件 / +74825 −13）。
> 环境：Windows + OCCT prebuilt 8.0.1，`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-D5`、`RUST_TEST_THREADS=1`、`cargo -j 1`。
> 纪律：本审查**未提交任何东西**。破坏性验证的临时改动全部用 `git checkout -- <file>` 还原，
> 结束时 `git status --short` 为空（本文件除外）。临时探针测试文件已删除。

---

## 1. 判定

**有条件可信**。三条 required 判据全部复跑通过且数值与报告逐位一致；OCCT 权威导入路径是真实且
必要的修复（破坏性验证 ④ 证明回退到 analytic-first 判据即红）；NIST 样本是真实第三方文件，
**CATIA V5 参考值由我用同一 CATIA 实例逐件复测 6/6 完全一致**（非产品自报循环）。
**阻塞项 0，条件 2**（均可由 Lead 一句话裁定，不需要返工重写）：

- **C1（中，必须处置）**：非 occt 构建下 `aether_import_step` 对第三方 STEP **静默返回错体**
  （我实测 ctc_01 14 632 624.05 mm³ / −0.083%，ctc_04 20 984 858.48 mm³ / +19.8%，`supported:true`、
  `degraded:false`、`MANIFOLD_SOLID_BREP`），正是本 WP 声称消灭的 LIE；且 `REPORT.md:50-51` 明确写
  "退化构建…第三方文件**显式失败**" —— 这句与实测不符。产品默认 `aether-app` 已开 occt，所以这是
  "库默认构建配置"问题而非出货路径问题，故计条件不计阻塞。处置二选一：在非 occt 构建让该工具
  `supported:false`（或 `#[cfg(feature="occt")]` 注册），或至少把真实行为写进 REPORT §5 并列为已知限制。
- **C2（中低，需 Lead 明确接受）**：为落地导入入口新增了 `crates/aether-kernel/src/auto_kernel.rs`
  的 25 行（`read_step_occt`），该文件**不在** plan §4 的 WP-D5 scope（`kernel-occt/src/io.rs`、server、mcp）
  与 §3 四件套第 1 条"diff 不越界"之内。改动是纯新增、零行为回写、REPORT §4 已如实披露、且从设计上
  确实需要 AutoKernel 句柄表（io.rs 里现成的 `read_step` 无 AutoKernel 句柄分配）。请 Lead 以
  "已披露的 additive scope 扩展"备案接受，或要求补一条 plan errata；不构成正确性阻塞。

另有三处轻微证据/测试瑕疵（不阻塞，建议顺手修）：样本 `-e2` 标注与文件自述版本不符、
PROVENANCE 关于 "B-spline surfaces / p-curves" 的实体描述与文件不符、不可读测试的"workspace 不变"
断言偏弱。详见 §7。

---

## 2. 判据复跑表（全部由本审查代理亲自执行）

| # | 判据 | 命令 | 期望 | 实测 | 结论 |
|---|---|---|---|---|---|
| 1 | `import_own_step_roundtrip_1e6` | `cargo test -j 1 -p aether-app --test wp_d5_step_import -- --nocapture` | 相对 ≤1e-6 | before 393181.661776905 → after 393181.661776910 mm³，**rel 1.288e-14**；schema AP242、MANIFOLD_SOLID_BREP、degraded=false、17 faces、watertight、再导出合法 | **PASS** |
| 2 | `nist_benchmark_volume_within_tol` | 同上 | 5 件 ≤1e-5 | 1.839e-08 / 1.845e-08 / 4.179e-08 / **6.217e-07** / 1.044e-08；每件 face/edge/bbox/schema/representation 断言通过；fixture×常量交叉校验通过 | **PASS** |
| 3 | `unreadable_import_is_explicit` | 同上 | 8 例全 4xx+reason，非 404，有正控制 | 实测 400/422 混合：空 body 400、非 STEP 422、有 schema 无 solid 422、截断自有导出 422、缺 payload 400、双 payload 400、不存在路径 422、非法 JSON 400；无 handle/volume；正控制先成功导入 | **PASS** |
| — | app 门禁全量 | 同上 | 5/5 | **5 passed / 0 failed**（25.83 s） | PASS |
| — | MCP 门禁（occt） | `cargo test -j 1 -p aether-mcp --features occt --test wp_d5_import_step -- --nocapture` | 5/5 | **5 passed / 0 failed**（2.54 s）；MCP 体积 rel 2.910e-16、6 面 12 边、bbox 100×80×50 | PASS |
| — | MCP 门禁（默认无 occt） | `cargo test -j 1 -p aether-mcp --test wp_d5_import_step` | 4/4 | **4 passed / 0 failed**（与报告 §2 第 7 行一致；第 5 条 NIST-path 测试 `#[cfg(feature="occt")]` 不可见） | PASS |
| — | 要求套件 | `cargo test -j 1 -p aether-kernel-occt -p aether-app -p aether-mcp --features occt --no-fail-fast` | 全绿 | **exit 0；43 个测试目标 / 252 passed / 0 failed / 0 ignored**（破坏性验证还原后再跑一次仍为 43/252/0，exit 0） | PASS |
| — | fmt | `cargo fmt --all -- --check` | exit 0 | **exit 0**（空输出） | PASS |
| — | clippy | 报告声称 exit 0 | — | **未复跑**（见 §8） | 未验证 |

与归档日志对照：`raw/final_app_gate.log` 5/5、`raw/final_mcp_gate.log` 5/5、
`raw/final_suite_occt_nff.log` 252/0/0 —— 数值与本次复跑一致（`raw/final_suite_occt_nff.log` 中
`test result` 行汇总同样是 252 passed / 0 failed / 0 ignored）。

---

## 3. 破坏性验证记录

协议：临时改一处 → 跑目标测试（期望红）→ `git checkout -- <file>` 还原 → 确认 `git diff` 空。
最后再跑一次完整 required 套件确认回绿（43/252/0，exit 0）。

| # | 破坏方式 | 位置 | 命令 | 观测 | 还原 |
|---|---|---|---|---|---|
| ① | 往返期望值改错（容差 1e-6 → 0.0，即要求"零误差"） | `crates/aether-app/tests/wp_d5_step_import.rs:48` | `cargo test -p aether-app --test wp_d5_step_import import_own_step_roundtrip_1e6` | **exit 101**：`panicked at wp_d5_step_import.rs:200: STEP round-trip volume drift 1.288e-14 > 0.0e0` | `git checkout --` 后 diff 空 |
| ② | NIST 期望值换成产品自报（第 1 件 CATIA 14 644 823.575 → OCCT 实测 14 644 823.305613；fixture 不动） | `crates/aether-app/tests/wp_d5_step_import.rs:61` | `cargo test -p aether-app --test wp_d5_step_import nist_benchmark_volume_within_tol` | **exit 101**：`panicked at wp_d5_step_import.rs:362: fixture row 0 CATIA volume must equal the frozen oracle (no silent oracle edits)` —— 单点替换被 fixture×常量双钉交叉校验抓住 | 同上 |
| ③ | 不可读改回 200（`Err` 分支 422 → 200） | `crates/aether-app/src/server.rs:404` | `cargo test -p aether-app --test wp_d5_step_import unreadable_import_is_explicit` | **exit 101**：`plain text that is not ISO 10303-21` 得到 HTTP 200，`panicked at wp_d5_step_import.rs:284: must be an explicit 4xx client/payload error, got 200` | 同上 |
| ④ | **回退核心修复**：产品入口由 `read_step_occt` 改回 trait `read_step`（analytic-first） | `crates/aether-mcp/src/tools.rs:1270-1271` | `cargo test -p aether-app --test wp_d5_step_import nist_benchmark_volume_within_tol` | **exit 101**：首件 `imported volume 14632624.052264 vs CATIA 14644823.575000, relative error 8.330e-4 > 1.0e-5` —— 证明"改走 OCCT"确实是判据变绿的必要条件，不是装饰 | 同上 |

②的说明（重要，避免误读）：只改测试常量 → 红（fixture 交叉校验）；若同时改 fixture 与测试常量，
体积断言会变成"产品自报对产品自报"而绿。也就是说**测试逻辑本身无法阻止作者同时伪造 oracle**；
oracle 独立性靠的是 CATIA 原始回读证据 + 本次 §5 的直接复测。这一点我如实记录。

还原后验证：`cargo test -j 1 -p aether-kernel-occt -p aether-app -p aether-mcp --features occt --no-fail-fast`
→ exit 0，43 目标 / 252 passed / 0 failed / 0 ignored；`git status --short` 为空。

附注：破坏性②第一次执行时遇到 `vendor/cadrum/build.rs:110` 的 OCCT 解压竞态（共享
`target/occt-prebuilt` 被并发构建触碰，`拒绝访问 (os error 5)`），重跑即通过；与本 WP 代码无关，
不计入判据。

---

## 4. 反向发现核验：analytic-first 静默错体（+19.8%）与修复真实性

用临时探针（`aether-kernel` 测试，已删除）直接对 6 个提交样本调用 **trait `read_step`**（契约 D16 #20
的 analytic-first 路径）与 **`read_step_occt`**（产品入口路径），并与 CATIA 参考值比较：

| 样本 | trait `read_step`（D16 #20） | `read_step_occt`（产品入口） | CATIA 参考 | 结论 |
|---|---|---|---|---|
| ctc_01 | **Ok, backend=Analytic, 14 632 624.052264 mm³（−0.0833%）** | 14 644 823.305613 | 14 644 823.575 | 静默错体，与 REPORT 的 +0.083% 一致 |
| ctc_03 | Ok, Analytic, 332 122.734869（−5.0e-7） | 332 122.907627 | 332 122.9015 | 解析器恰好接近（但仍非权威） |
| ctc_04 | **Ok, Analytic, 20 984 858.475012 mm³（+19.77%）** | 17 519 780.218756 | 17 519 779.4866 | 静默错体，与 REPORT 的 +19.8% **逐位一致**（20 984 858.475012） |
| ftc_11 AP242 | 解析失败 → 回落 OCCT（backend=Occt，正确） | 5 135.058392 | 5 135.0552 | 该件 trait 路径碰巧会回落 |
| stc_06 | **PANIC：`index out of bounds: the len is 2 but the index is 3`** | 3 323 540.520294 | 3 323 540.4856 | 与 REPORT「`step_parser.rs:182` panic」一致；`step_parser.rs:182` 确为未检查下标 `oep[3]` |
| ftc_11 rb（AP203） | Ok, Analytic, **5 128.395389 mm³（rel 1.93e-4）**，且面积 9 320.74 vs CATIA 5 474.48（错 70%） | 5 129.386136 | 5 129.3845 | 又一静默错体；若走 trait 路径该件也过不了 1e-5 门 |

结论：**报告的反向发现属实**（+0.083% / +19.8% / panic 三件事全部复现），且这些文件都是
`MANIFOLD_SOLID_BREP` 单实体精确 B-Rep（每件 1 个 `MANIFOLD_SOLID_BREP`、0 个 `FACE_SURFACE`），
解析器"只理解一半也不拒绝"的根因判断成立。破坏性验证 ④ 进一步证明产品入口改走 OCCT 是必要的。

---

## 5. Oracle 独立性核验：CATIA V5 参考值直接复测

证据里 `raw/catia_reference_measurements.json` 记录 6 件 CATIA 回读；`raw/catia_nist_ftc11_ap203.jpg`
截图确认 CATIA V5 会话真实打开过 `nist_ftc_11_asme1`（中文界面、模型树、Solid1、垫圈状零件）。
我进一步用**本机 CATIA V5 automation（`catia_open_document` + `catia_get_inertia`）逐件重开 6 个
提交样本、重读质量属性**，结果与归档回读**完全一致**：

| 样本 | 归档 CATIA volume / area / centroid | 我复测 CATIA | 一致？ |
|---|---|---|---|
| ctc_01 | 14 644 823.575 / 807 080.819 / (−2.2926, −1.3635, −32.2974) | 14 644 823.575 / 807 080.819 / 同 | ✅ 逐位一致 |
| ctc_03 | 332 122.9015 / 354 787.6521 / (−118.3297, 242.8642, 69.3169) | 332 122.9015 / 354 787.6521 / 同 | ✅ |
| ctc_04 | 17 519 779.4866 / 1 022 497.0562 / (−0.008, 360.9459, −7.8767) | 17 519 779.4866 / 1 022 497.0562 / 同 | ✅ |
| ftc_11 AP242 | 5 135.0552 / 5 473.6569 / (0.0083, 0.0001, −0.3504) | 5 135.0552 / 5 473.6569 / 同 | ✅ |
| stc_06 | 3 323 540.4856 / 283 414.4545 / (109.6001, −0.0001, 29.0087) | 3 323 540.4856 / 283 414.4545 / 同 | ✅ |
| ftc_11 rb AP203 | 5 129.3845 / 5 474.477 / (0, 0, −0.3513) | 5 129.3845 / 5 474.477 / 同 | ✅ |

**oracle 不是产品自报循环**：if 参考值取自产品输出，误差会是 ~1e-14 而不是实测的 1.8e-8～6.2e-7；
且 CATIA 的 area/centroid 与 OCCT 独立算出的 area/centroid 在 1e-8～1e-5 量级吻合（例如 ctc_04
CATIA 1 022 497.0562 vs OCCT 1 022 497.095585；ftc_11 area 差 1.05e-5、volume 差 6.2e-7），
说明两者是**两个不同内核各自积分同一 B-Rep**，误差量级与"独立测量"完全自洽。
容差 1e-5 依据成立：仓库既有精确 B-Rep CATIA 目录容差确为 0.5%（`scripts/catia_audit_common.py:75`、
`crates/aether-app/tests/fixtures/catia_volume_baselines.json` policy），5e-3/1e-5 = **500×**；
1e-5/6.217e-7 = **16.1×**；且 6 件样本实测无 `B_SPLINE_SURFACE`、只有 plane/cylinder/cone/sphere/torus
（B_SPLINE 实体全是 `B_SPLINE_CURVE_WITH_KNOTS`），属"无自由曲面的精确 B-Rep"，用 0.5% 目录作比较对象正确。
容差三处冻结（PROVENANCE / reference_volumes.json / 测试常量）且测试交叉校验，破坏性②证明单点改动会红。

样本真实性：6 个 STEP 的 HEADER 均自述 "from the NIST MBE PMI Validation and Conformance Testing
Project"；`NIST_README.txt` 为原文（说明由不同 CAD 软件生成、软件名已移除）；每件恰 1 个
`MANIFOLD_SOLID_BREP`、0 个 `FACE_SURFACE`；提交字节的 SHA-256/大小与 `reference_volumes.json`
**6/6 一致**（我用 python 重算）。真实的第三方文件成立（无法与 NIST 官方 zip 比对 digest，见 §8）。

---

## 6. 变更面与红线检查

| 项 | 结果 |
|---|---|
| 变更文件 | 36 个：产品代码 4 个（`aether-app/src/server.rs` +93、`aether-kernel/src/auto_kernel.rs` +25、`aether-mcp/src/tools.rs` +356/−13、`aether-mcp/src/server.rs` +9/−9）+ 2 个新测试文件 + `docs/evidence/waves/WP-D5/**` + `docs/evidence/gate_s/case_change_records/WP-D5.json` |
| 契约 | **零改动**：`git diff master...HEAD -- crates/aether-contracts docs/evidence/T15.0b_contract.md` 为空；D16 #20 正文（"先解析，失败/空则 OCCT" + volume>0 && faces 非空 判据）与实现 `auto_kernel.rs:613-635` 一字未变 |
| 新 trait 方法？ | **否**。`read_step_occt` 是 `impl AutoKernel` 的**固有方法**（`auto_kernel.rs:301`），不是 `GeometryKernelTrait` 方法，未改 trait、未改 20 方法路由矩阵；REPORT §5.2 建议将来补 v4 条款，属建议而非遗漏 |
| 删测试/加 ignore | **无**：`git diff -U0 -- '*.rs' \| grep '^-.*#\[test\]'` 空；新增 `#[ignore]` 空 |
| 既有断言削弱 | **无**：被删的 `assert` 全文只有 26→27 两处精确计数及其注释（`aether-mcp/src/server.rs:226-233`、`aether-mcp/src/tools.rs:3296-3310`）。断言仍是 `assert_eq!` 精确相等，且新工具名被 pin 进名单；27 与 `list_mcp_tools()` 实测一致，属任务要求的合理增长（同 WP-D1 24→25、WP-I10 25→26 先例） |
| Gate-S 基线 | `tools/gate_s/**` 零改动；用例以 `waves/WP-D5/gate_s_cases_draft.json`（9 条，additive）+ `case_change_records/WP-D5.json` 交接，`approved_by: PENDING`，符合 §5.2-2 的"改断言必须写 case_change_record"要求 |
| 写范围 | 越界 1 处：`aether-kernel/src/auto_kernel.rs`（见 §1 C2）。`aether-mcp/src/server.rs` 只改工具计数测试，`case_change_record` 是 §5.2-2 要求的产物，属合理 |
| 新增测试 | 10 个（app 5 + mcp 5），与报告一致；其中 1 条 occt-only |
| 不可读 8 例 | 真 4xx + JSON reason，测试断言 `!= 404`、`error != "Not found"`、无 handle/volume，且**有正控制**（先成功导入一件再测拒绝）——防住"404 也算显式错误" |
| `read_step_occt` 落点 | `auto_kernel.rs:302` 直接调 `self.occt.read_step`（`kernel-occt/src/io.rs:84-132`），空/多实体/退化（volume≤0 或 0 面）由 reader 拒绝；`MANIFOLD_SOLID_BREP` 由文件实体分类，schema 由 `FILE_SCHEMA` 读出并 `validate_schema_against_step` 强制（D17 规则 4 文件半边） |

---

## 7. 问题清单（按严重度）

1. **[中] 非 occt 构建引入新的静默错体，且 REPORT 的相关陈述与实测相反。**
   `crates/aether-mcp/src/tools.rs:1270-1273`：`#[cfg(feature="occt")]` 用 `read_step_occt`，
   `#[cfg(not(feature="occt"))]` 用 trait `read_step`（analytic-first）。我在默认（无 occt）`aether-mcp`
   下直接 dispatch，实测：`nist_ctc_01` → `supported=true, volume=14632624.05, degraded=false,
   representation="MANIFOLD_SOLID_BREP"`；`nist_ctc_04` → `20984858.48`（+19.8%），**都是 200/成功、
   无任何降级标记**——正是本 WP 要消灭的 LIE，也违反 D17 规则 5（"拿不到正确结果必须 Err"）。
   `docs/evidence/waves/WP-D5/REPORT.md:50-51` 写"退化构建…第三方文件**显式失败**"，与实测不符；
   报告 §5 也未把这一限制列入。产品默认 `aether-app`（`crates/aether-app/Cargo.toml:22 default=["occt"]`）
   不受影响，故非阻塞，但需要处置（见 §1 C1）。
2. **[中低] 已披露的写范围越界。** `crates/aether-kernel/src/auto_kernel.rs:279-305` 不在
   `docs/NEXT_ROUND_PLAN_V3.md` §4 WP-D5 的 scope（`crates/aether-kernel-occt/src/io.rs`、server、mcp）
   与 §3 四件套第 1 条"diff 不越界"内；REPORT §4 已如实列出，属 additive、零回写，从设计上确有必要
   （AutoKernel 句柄分配只能在 AutoKernel 内做）。需 Lead 备案接受（§1 C2）。
3. **[低] `nist_ftc_11_asme1_ap242-e2.stp` 的版本标注与文件自述不符。**
   `docs/evidence/waves/WP-D5/nist_samples/PROVENANCE.md:29` 与 `REPORT.md:77` 标为 "AP242 e2"，
   但文件内部 `FILE_NAME('nist_ftc_11_asme1_ap242-e1.stp', …)`，`FILE_SCHEMA` 的 AP242 版本串
   `{1 0 10303 442 1 1 4}` 与其他 **e1** 样本（ctc_01、ctc_04）相同，而 e2 样本 ctc_03 是
   `{1 0 10303 442 3 1 4}`、e3 样本 stc_06 是 `{1 0 10303 442 4 1 4}`。即该文件内容应为 **e1**，
   提交文件名被标成 e2。不影响体积门（判据只断言 schema=AP242、不断言 edition），但证据表描述不准确。
4. **[低] PROVENANCE 对样本外来实体的描述与实体普查不符。**
   `PROVENANCE.md:78-79` 称样本带来 "B-spline **surfaces**, p-curves"；实测 6 件样本
   `B_SPLINE_SURFACE`=0、`PCURVE`/`SURFACE_CURVE`=0，B_SPLINE 实体全是 `B_SPLINE_CURVE_WITH_KNOTS`，
   曲面仅为 plane/cylinder/cone/sphere/torus。建议改为 "B-spline curves、PMI、复合公差"（PMI 实体确实存在：
   每件 8–47 个 `GEOMETRIC_TOLERANCE`、多个 `DIMENSIONAL_CHARACTERISTIC_REPRESENTATION`）。
5. **[低] `unreadable_import_is_explicit` 的"失败不改动 workspace 体"断言偏弱。**
   `crates/aether-app/tests/wp_d5_step_import.rs:312-322`：只断言 `last_final_handle.is_some()` 且
   `!= seeded_handle`，**没有把它与正控制导入返回的 handle 比较**。若某个拒绝路径把活动体换成另一个
   导入体，该测试仍绿。代码本身在失败时先 `Err` 返回、不会进入激活分支，所以只是测试强度问题；
   建议补 `assert_eq!(after_handle, Some(valid_import["handle"].as_u64().unwrap()))`。
6. **[很低] REPORT §5.5 "PMI/语义元数据未解析" 表述过宽。** 解析器实际已解析 AP242 PMI 条目
   （`crates/aether-kernel/src/step_parser.rs:222-260`，`GEOMETRIC_TOLERANCE`/`DATUM_FEATURE`/
   `DIMENSIONAL_SIZE_WITH_PATH`）；对"本 WP 的 OCCT 导入产品路径不暴露 PMI"这一事实陈述是成立的，
   但读起来像全项目未解析。建议限定为"导入产品入口不返回 PMI 语义，PMI 的导入/校验属 WP-I2"。

非问题（已核对无误）：REPORT 的 +0.083% / +19.8% / panic、三件套数值、252 套件数、
8 例状态码分布、工具 26→27、契约零改动、D16 #20 语义未动、`read_step_occt` 为 additive——均属实。

---

## 8. 未验证处（明确未验证，不猜）

1. **多实体拒绝的两条实测记录无法复核**：REPORT 称 `nist_ctc_02`（2 solids）、`nist_ftc_10`（5 solids）
   被 `read_step` 拒绝，这两件文件**未提交**（5.2 MB 只提交了 6 件），无法复跑。代码层面
   `kernel-occt/src/io.rs:127-131` 确实拒绝 >1 实体，机制成立。
2. **面片化 STEP 被拒的实测记录无法复核**：REPORT 称 `nist_ftc_08_..._tg.stp` 被 OCCT reader 判为
   退化（负体积，272 面）拒绝；该文件未提交，无法复跑。代码层面 `io.rs:114-119` 确实拒绝 volume≤0
   或 0 面，机制成立。
3. **clippy 未复跑**（报告声称 exit 0）。本审查只复跑了 `cargo fmt --check`（exit 0）。clippy 属报告
   §2 第 11 行的自述，未独立验证。
4. **NIST 原始 zip 完整性未验证**：无法从本机比对官方数据集 SHA-256；只能确认（a）文件 HEADER 自述
   来自 NIST MBE PMI 项目、（b）`NIST_README.txt` 内容自洽、（c）提交文件 digest 与 fixture 一致、
   （d）实体结构与"单实体精确 B-Rep"一致。伪造 5 MB 真实 NIST 文件不现实，但"与官方 zip 逐字节相同"
   这一点无第三方比对基准。
5. **ubuntu/非 Windows 未验证**：与 REPORT §5.9 的 not_covered 一致（所有实测在 Windows 完成）。
6. **大规模/流式性能未验证**：与 REPORT §5.7 一致（最大样本 1.9 MB / 483 面）。
7. **非 occt 的 `aether-app` 构建未验证**（不是产品默认；我只验证了默认 occt 的 app 与默认无 occt 的 mcp 库）。
8. **Gate-S 未实际运行**：9 条用例只是 `waves/WP-D5/gate_s_cases_draft.json` 草稿，`tools/gate_s/**` 未合并，
   `case_change_record` 为 PENDING；报告已如实说明需 Lead/gate-fix 合并仪器扩展，属交接状态而非完成态。
9. **CATIA 参考值的时间一致性未验证**：数值已用同一 CATIA 实例 6/6 复现，但无法证明归档截图与
   归档 JSON 是同一次会话；`catia_diagnose` 输出在 JSON 里是自述文本，未见独立日志（只有一张截图）。

---

## 9. 报告 §5 not_covered 如实性检查

| 报告 not_covered 项 | 本审查核验 | 结论 |
|---|---|---|
| 多实体/装配 STEP | 代码拒绝逻辑成立（`io.rs:127-131`）；两件样本未提交，实测记录不可复核 | 如实（有一分证据缺口） |
| 可读面片 STEP 正向验收 | 无正向面片样本；`FACE_SURFACE` 分类代码存在（`tools.rs:167-187`） | 如实 |
| PMI/语义元数据 | 导入产品路径确实不返回 PMI；解析器有部分 PMI 解析（见 §7-6 措辞问题） | 基本如实 |
| DXF/IGES 导入 | 仓库无 `read_iges`/`read_dxf` 导入函数（只有导出） | 如实 |
| 大规模/流式性能 | 未见流式/超时预算实现（一次性同步调用） | 如实 |
| ubuntu/非 Windows | 全部实测在 Windows | 如实 |
| （报告另列）单实体契约 D11 限制 | 与 `D11` 契约一致 | 如实 |

`fixed/resolved/not_covered` 数字：M04=fixed、M05/M27=partial 计入 resolved、not_covered=6 —— 与 register
的 `coverage`（M04=full，M05/M27=partial）一致，口径诚实。注意 M04 register 标题含"6 端点/24 工具/CLI 概无"，
本 WP 补了 HTTP+MCP 两条通道，**CLI 仍无 STEP 导入**；plan §4 WP-D5 的动作只要求 `POST /api/import/stp` + MCP，
故判 fixed 可接受，但建议在 M04 的 fixed_evidence 里注明 CLI 未覆盖。

---

## 10. 关键证据与复跑命令索引

本审查使用的原始日志（**未提交**，位于 `G:/newcad/target/tmp/`）：`d5_rev_suite.log`、
`d5_rev_suite_after.log`、`d5_rev_app_gate.log`、`d5_rev_mcp_gate.log`、`d5_rev_mcp_default.log`、
`d5_rev_analytic_probe.log`、`d5_rev_probe2.log`、`d5_rev_nonocct_probe.log`、`d5_destr1.log`、
`d5_destr2b.log`、`d5_destr3.log`、`d5_destr4.log`、`d5_rev_fmt.log`。

```bash
cd /g/newcad/.worktrees/WP-D5
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"; export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-D5
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1

# 三条 required + 全量套件
cargo test -j 1 -p aether-app --test wp_d5_step_import -- --nocapture
cargo test -j 1 -p aether-mcp --features occt --test wp_d5_import_step -- --nocapture
cargo test -j 1 -p aether-kernel-occt -p aether-app -p aether-mcp --features occt --no-fail-fast
cargo fmt --all -- --check
```
