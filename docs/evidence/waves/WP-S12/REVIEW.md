# WP-S12 独立审查报告 — STEP schema/元数据（D01/D04/M26 的一半）

> 审查代理：rev-s12（无项目历史记忆，仅依据本 worktree + 复跑证据）· 2026-12-06 03:19–03:45
> 对象：`task/WP-S12` HEAD `2c8b681`（base `7d0ed2d`；审查时 master 已前进到 `7a47a95`，含 WP-S7 合并）
> 纪律：未改任何代码/测试/未提交；临时破坏性改动均用 `git checkout --` 恢复，最终 `git status --porcelain` 为空。

## ① 判定

**可信（附 2 项合并前须处理的条件；0 项硬阻塞）。**

三条判据全部独立复现为绿，两后端都真实生效，破坏性回滚均能变红；两处既有断言更新经验证是**加强/换题材**而非放宽，且其中被替换掉的那条保护（S1 空载荷→非 2xx）仍能被抓住。阻塞性问题的性质是"证据文本与事实不符 / scope 例外需 Lead 签字"，不是产品能力造假。

**条件 A（必须改文档）**：`docs/evidence/gate_s/case_change_records/WP-S12.json:107,150` 声称既有 full 用例 `B-J-partname` 会随本次修复 LIE→PASS。实测（full 模式单用例，修复后二进制）**仍为 LIE**：该用例的 export 步骤不带 `part_name`，走 HTTP 默认 `AetherPart`，不可能含 `GBX-45-HOUSING`。这是该用例自身的旧缺陷，不是本 WP 引入，但记录写错了，且会误导"full 模式 D04 已清零"。合并前应改为"仍 LIE / 需另案修该用例"，或明确 full 模式 D04 残余 1 条。

**条件 B（必须 Lead 明确批准）**：本 WP 改了两个不在 §4.2 声明 scope 内的文件——`crates/aether-mcp/src/server.rs`（17 工具结构测试的 bundle 单元格）、`crates/aether-app/tests/wp_s1_status_honesty.rs`（S1 空载荷控制）。二者都是"缺陷修好后原断言变成钉缺陷"的必然结果，且改动方向为加强/换仍为空载荷的 dxf 通道，但严格说超出 WP 写范围，需 Lead 按 HANDOVER §4 红线 5 签字认可（REPORT §4/§5-5 已披露并给理由）。

## ② 判据复跑表

环境：`cd /g/newcad/.worktrees/WP-S12`；`PATH+=/c/Users/zsfzr/.cargo/bin`；`TMP/TEMP=G:\newcad\target\tmp`；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S12`（occt 用 `...-WP-S12-occt`）；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_msvc_MD`；`cargo -j 1 --offline`。

| # | 判据 / 项 | 复跑命令（摘要） | 实测 | 结论 |
|---|---|---|---|---|
| 1 | `step_product_name_is_part_name`（两后端） | `cargo test -p aether-kernel --test wp_s12_step_metadata`；`cargo test -p aether-mcp --lib step_product_name_is_part_name`；`cargo test ... --features occt ... step_product_name_is_part_name_on_an_occt_written_step` | kernel 5/5、mcp 1/1、occt-only 1/1 通过；独立产品探针（`/api/export/stp`，part_name=`REV-S12-PART`）：default 与 occt **四件全部** `FILE_NAME('REV-S12-PART.stp')` + `PRODUCT('REV-S12-PART','REV-S12-PART')`，OCCT writer 的 `Open CASCADE Shape Model`/`COMPOUND` 被替换；byte-diff 仅 2 行（FILE_NAME/PRODUCT），344 行其余逐字节相同 | **PASS** |
| 1b | 冻结 Gate-S `C-AUDIT-D04-partname-fast`（未改既有用例） | 用**当前 master** 仪器：`python tools/gate_s/run.py --fast --ids C-AUDIT-D04-partname-fast --builds default --no-coverage --binary-default <base2\|fixed>` | 基线二进制 **LIE**（`step_contains:GBX-45-HOUSING` 失败）→ 修复后 **PASS** | **PASS** |
| 2 | `iges_entity_written`（default 构建） | mcp `iges_entity_written`；独立产品探针 `/api/export/igs` | 盒 6×190（2349 B）、盒+通孔 6×190+1×192（2673 B）、柱 2×190+1×192（1296 B）；全部 80 列、S/G/D/P 段自洽（T 行计数==实际行数）、`bundle_info.igs_entity_count`==文件 DE 对数；修复前同件均 **501 + 0 实体** | **PASS** |
| 2b | 不可写件显式失败（负向） | `cargo test -p aether-mcp --lib iges_`（2 条）；产品探针 fillet | fillet（无 exact B-Rep）→ HTTP 501 + 明确原因；无 exact B-Rep/球面/空 B-Rep 三个单测全绿；occt 构建保持 501 + "requires the analytic B-Rep…contract D10"（D14 opt-in + WP-K5 通道，设计如此） | **PASS** |
| 3 | `bundle_reports_schema`（D01，WP0.3 已满足，本 WP 复跑） | `cargo test -p aether-mcp --lib bundle_reports_the_schema`；当前 master 冻结用例 `run.py --fast --ids wp03-schema --builds default,occt`（两 WP-S12 二进制） | mcp 测试绿；`wp03-schema-default/occt` 均 **PASS**，`bundle.schema="AP242"` == 发货字节 `FILE_SCHEMA`（`bundle_schema_matches_file` observed actual==reported） | **PASS（属 WP0.3，本 WP 仅复跑）** |
| 4 | 默认套件 | `cargo test -j 1 -p aether-kernel -p aether-mcp --offline --no-fail-fast` | **22 个测试目标 / 106 passed / 0 failed / 0 ignored**（破坏性验证前、恢复后各跑一次，数字一致） | **PASS** |
| 5 | occt 变体 | `cargo test -j 1 -p aether-kernel -p aether-kernel-occt -p aether-mcp --features occt --offline --no-fail-fast` | **35 目标 / 207 passed / 1 failed / 0 ignored**；唯一失败 `wp_s10_mcp_decompile::mcp_decompile_reports_lossy`（+49.6234% vs 期望 48.4404±1）。在 **base commit 7d0ed2d 的临时 worktree** 用同 target 重编译后**逐字复现**同一失败（见 `G:/newcad/target/tmp/rev/base_occt_s10.log`）→ 非本 WP 的账 | **PASS（除既有 S10 跨 feature 红）** |
| 6 | 新增 Gate-S 用例端到端（4 条，staged patch+draft） | 自建 scratch 仪器（当前 master `tools/gate_s` + LF 归一化 patch + case draft）双构建跑 base/fixed | 基线 **LIE=4 / pass=0**；修复后 **PASS=4 / LIE=0**（与作者报告一致，独立复现） | **PASS** |
| 7 | 两处既有断言更新 | 见 ③-④ 与"额外检查" | bundle 单元格：删除"IGS 必须为空"，改为"非空 + `igs_entity_count>0` + 不再 unavailable"（加强）；wp_s1：IGES 改断言 200+≥2 条 DE，空载荷控制改用仍真空的 `/api/export/dxf` | **可接受（见条件 B）** |

## ③ 破坏性验证记录

全部在同一 worktree 临时改、跑、`git checkout --` 恢复；恢复后默认套件重跑 106/0，worktree 干净。

| # | 回滚的 hunk | 变红的测试 | 恢复后 |
|---|---|---|---|
| ① | `crates/aether-mcp/src/tools.rs:2239` 把 `retitle_step_part_name(&stp_content, part_name)` 换成 `Ok(stp_content.clone())`（=导出层不再改名） | `tools::tests::step_product_name_is_part_name` **FAILED**（`FILE_NAME must carry the requested part name, got ISO-10303-21;`）。注意：kernel 的 `step_product_name_is_part_name` 等 5 条辅助单测**仍绿**——说明只有 mcp 集成测试钉住了"导出层真的接线" | 绿 |
| ② | `tools.rs:872` 让 `build_iges_channel` 跳过 analytic 分支（`solid.exact_brep.as_ref()` → `None::<&ExactManifoldSolidBRep>`，=写出关掉） | `tools::tests::iges_entity_written` **FAILED**；`aether-app` 的 `export_igs_empty_payload_is_error` **FAILED**（IGS 变 501）。负向单测 `iges_refuses_...` 仍绿（它测的是 writer 直调，不测接线） | 绿 |
| ③ | `tools.rs:2351` 把实测 schema 改回 pre-WP0.3 形态 `(Value::Null, Value::Null)`（=不再从字节读 schema） | `tools::tests::bundle_reports_the_schema_its_step_bytes_declare` **FAILED**（`schema` null != AP242）；契约库测试 `schema_must_match_step_file_schema` 仍绿（库层未被破坏，坏的是产品接线） | 绿 |
| ④ | 额外验证 S1 控制仍有牙：`crates/aether-app/src/server.rs:268` 把 `if data.is_empty()` 改成 `if false && data.is_empty()`（=恢复 S1 的"空载荷也回 200"） | `wp_s1_status_honesty::export_igs_empty_payload_is_error` **FAILED**：`POST /api/export/dxf with an empty sheet-metal payload must be a 4xx/5xx refusal, got 200 with 0 bytes` → 换题材后的控制**确实仍能抓住 S1 的谎** | 绿（3/3） |

## ④ 问题清单（按严重度，文件:行号）

**P1（中，须改）** `docs/evidence/gate_s/case_change_records/WP-S12.json:107`（及 `:150`）：`B-J-partname` 不会翻绿。实测修复后 full 模式单用例 = `lie`（`step_contains GBX-45-HOUSING` fail；该用例 export 不带 part_name，HTTP 默认 `AetherPart`）。记录应改为"仍 LIE，需另案修用例/或 full 模式 D04 残余 1"。复核证据：`G:/newcad/target/tmp/rev/rev_bj_fixed.json`。

**P2（中低，合并证据时须标注）** `docs/evidence/waves/WP-S12/gate_s_wp_s12_after_fix.json`（及 `d04_after_fix_default.json`、`igs_fix.json`）`tested_source_commit = 7d0ed2df`，但被测二进制是 WP-S12 工作树构建（commit `2c8b681`，mtime 03:12；REPORT:66 亦写明）。字段 basis 是 `--tested-source-commit` 自报，容易让人误读"修复后结果是在 base 源码上量的"。二进制 sha256/`stable_during_run` 均已记录、可审计，但 evidence 标注应改为 `2c8b681` 或"uncommitted worktree + binary sha"。

**P3（低，需 Lead 签字）** scope 例外：`crates/aether-mcp/src/server.rs:419-433`、`crates/aether-app/tests/wp_s1_status_honesty.rs:92-125` 不在 §4.2 WP-S12 scope（只列 `kernel/src/step_io.rs`、`kernel-occt/src/io.rs`）。改动必要（否则 `cargo test -p aether-mcp` / S1 判据必红）且方向为加强，见条件 B。

**P4（低）** `crates/aether-app/tests/wp_s1_status_honesty.rs:73` 测试名 `export_igs_empty_payload_is_error` 与内容已不符（IGES 现在是正向交付，空载荷控制用 DXF）。保留旧名是为 S1 test-name 台账，但应在 S1 的 ledger/记录里注明，否则后续审计会误判。

**P5（低）** `docs/evidence/waves/WP-S12/REPORT.md:71`："8 个测试函数"但同一行列出 9 个（kernel 5 + mcp 4，含 occt-only 1；默认可见 8）。纯计数笔误。

**P6（低，并入前处理）** `docs/evidence/waves/WP-S12/gate_s_patch.diff` 的正文行是 CRLF、头行是 LF，导致 GNU `patch` 在 LF 和 CRLF 树上都报 "different line endings"；实测 `git apply` 在 CRLF checkout（含当前 master `tools/gate_s/model.py`）**可干净应用**，且我用 LF 归一化后的 patch 在 scratch 仪器上跑通了 4 条新用例。建议归一化为 LF 后再入库（CI/Linux 友好）。

**P7（低，边界）** `crates/aether-kernel/src/step_io.rs:941-1037` `retitle_step_part_name`：① `part_name="x.stp"` 会得到 `x.stp.stp`；② 非 BMP 字符用 `\X2\` 编码 UTF-16 代理对，Part 21 严格口径应 `\X4\`。均不在 D04 判据内，无测试覆盖，记录为已知边界即可。

**P8（信息/口径）** IGES 写出的是**未裁剪支撑曲面**（仅 190/192，无 142/144 裁剪拓扑），HTTP 200 的文本 body 本身不带 `trimmed:false`（只有 MCP bundle 的 `bundle_info.igs_representation` 带）。REPORT §5-3 已如实披露；判据原文只要求"实体写出（非空）"，故不阻塞，但 Lead 应明确"可被第三方 CAD 当实体读入"不在本 WP 验收内。另：`/api/export/igs` 对平面/柱面件从此返回 200，S1 的"IGES 空载荷"控制已不存在题材，这是产品能力变化而非掩盖。

**P9（信息，WP0.3 账）** `bundle_reports_schema` 没有精确同名的测试：实际由 WP0.3 的 `tools.rs::tests::bundle_reports_the_schema_its_step_bytes_declare` + 冻结 Gate-S `wp03-schema-{default,occt}`（已并入 master）覆盖，本次均复跑绿。另注意：两后端现在都写 AP242，"measured 而非 requested 旗标"在产品内**已不可证伪**（写死 `"AP242"` 也会过该测试；只有改回 `null` 才红）。属 WP0.3 测试强度问题，不是本 WP 的造假。

## ⑤ 未能验证 / 明确"未验证"

1. **合并后（master `7a47a95`）的编译与测试未跑**。`git merge-tree --write-tree master task/WP-S12` 结果无冲突（自动合并 `step_io.rs`/`tools.rs`/`server.rs`；WP-S7 的 fail-closed 守卫与 D04 retitle 在 `write_step` 路径上语义相容——degenerate 在 trait 层已 `Err`，不会把空字节送进 retitle），但**合并树编译/测试仍须 Lead 按 §5.2 门禁跑**。
2. **全量 Gate-S**（`--fast`/`--full` 整个 corpus）未在本审查中跑；只跑了冻结 D04 单用例、冻结 wp03-schema 两条、以及自建 scratch 仪器的 4 条 staged 用例 + B-J 单用例。
3. `cargo test -p aether-app` 全量套件未跑（只跑 `--test wp_s1_status_honesty`，3/3 绿；REPORT §5-7 也只声称这一条）。
4. **第三方 CAD 读 IGES/STEP** 未验证（本机无法验证第三方读者）。
5. `use_ap242 = false` 导出路径 + retitle 未单独验证（无测试；代码路径同一 retitle，但未实跑）。
6. 三个 `--build-chassis/--build-turbofan/--build-porsche911` CLI 资产构建器仍用各自的固定模型名写 STEP（不经 retitle）；它们不是 D04 的 caller-part_name 导出通道，未纳入本次判据，也未被本 WP 改动。
7. 未验证 WP-S12 之外其它 WP（S10 等）的 occt 红是否还有别的同类；仅确认本 WP 增量未引入任何新的 occt/默认套件红。

---

### 附：本次审查产生的独立证据（均在 target/tmp，未入仓）

- `G:/newcad/target/tmp/rev/rev_probe.py` — 独立产品探针（只走 `/api/evaluate`、`/api/export/stp`、`/api/export/igs`，自己解析 FILE_NAME/PRODUCT/FILE_SCHEMA、自己数 IGES S/G/D/P/T 段）。
- `rev_base_default.json` / `rev_fixed_default.json` / `rev_base_occt.json` / `rev_fixed_occt.json` — 4 组双构建探针原始记录。
- `base_box.stp` / `fixed_box.stp` — 修复前后真实发货 STEP，byte-diff 仅 FILE_NAME/PRODUCT 两行。
- `rev_gs_base.json` / `rev_gs_fixed.json` — 冻结 C-AUDIT-D04 用例（当前 master 仪器）LIE→PASS。
- `rev_gs_wp03.json` — 冻结 wp03-schema 两用例双构建 PASS。
- `rev_gs_staged_base.json` / `rev_gs_staged_fixed.json` — 4 条 staged 新用例 LIE=4→PASS=4（scratch 仪器）。
- `rev_bj_fixed.json` — `B-J-partname` 修复后仍 LIE（P1 证据）。
- `wp_s12_test_default_review.log` / `wp_s12_test_default_restored.log` / `wp_s12_occt_review.log` / `base_occt_s10.log` / `wp_s1_app_review.log` / 4 份破坏性验证日志。
