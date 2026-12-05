# WP0.3 独立审查（STEP schema 全量收口 + 真 AP242）

> 审查代理：rev-03（无项目历史记忆，未参与实现）· 2026-12-06
> 对象：`task/WP0.3` @ `549322f`（worktree `G:/newcad/.worktrees/WP0.3`），merge-base = `bd767e2`，对照 master `78b17e3`
> 方法：读代码定根因 → 按 V3 §4.1 WP0.3 判据用**自己的命令**复跑 → 两处破坏性变异（临时改、按字节还原、复绿）
> 红线遵守：审查期间只临时改过 `crates/aether-mcp/src/tools.rs` 与 `vendor/cadrum/src/ffi.cpp` 做变异实验，均已还原（`git status` 干净；ffi.cpp sha256 与审查前一致）；未提交；本文件是唯一新增文件。
> 独立产物（未跟踪，便于复核）：`G:/newcad/target/tmp/rev03_evidence/`（我的抓取 STP/JSON）、`G:/newcad/target/tmp/*.log`。

## ① 判定

**可信（有条件）。0 个阻塞项；3 个条件（均为交接/记录/测试强度项，不阻塞代码合并）；问题 1 中 + 1 中低 + 5 低 + 2 告知。**

理由（一句话）：判据全部独立复现（A 路线 bundle 报的 schema 确实从 STEP 字节 `FILE_SCHEMA` 解析且与文件一致；B 路线 vendor 补丁确实让 OCCT 写出 AP242，revert 后立即变回 AP214 且测试红）；未发现删测试/放宽断言/吞错/自称 AP242 而文件不是；vendor 与 crates.io 0.9.2 逐字节只差一处补丁；`tools/gate_s` 相对基线零改动。
唯一实质弱点是 **MCP 层那条诚实测试对"回显请求旗标"这一变异没有鉴别力**（见 §③ D1A 与问题 P1）——它不推翻"代码是诚实的"，但意味着 A 路线的机器可验性目前落在**尚未并入冻结仪器**的 Gate-S 断言上。

条件（合并前/合并后应处理）：
- **C1**：`gate_s_patch.diff` + 2 条 case 必须由 gate-fix 并入仪器 v2 并用**最终提交**复跑；在此之前按 D-013，WP0.3 的 Gate-S 数字只能作参考。或由 WP0.3 补一条能区分"实测 vs 回显"的测试。
- **C2**：REPORT 的授权引用要更正（P4）：`tools.rs`/`step_io.rs` 的越 scope 依据是 master 台账 **D-015**（vendor + "schema 用实测值"），不是 D-010（D-010 只批 Gate-S 断言）；`crates/aether-kernel/src/step_io.rs` 的新增测试未被任何 D 记录点名。
- **C3**：合并后 `docs/CAPABILITY_SCOPE.md:22`（"OCCT 路径为 AP214"）与事实相反，需 WP0.4/WP-X2 更新；合并前不得把它当现状引用（属 under-claim，不是造假）。

## ② 判据复跑表（判据 / 报告声称 / 我的实测 / 命令 / 结论）

环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP0.3`（occt 为 `.../WP0.3-occt`）、`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`cargo -j 1 --offline`、输出重定向文件后读。

| # | 判据 | 报告声称 | 我的实测（命令/输出） | 结论 |
|---|---|---|---|---|
| 1 | **A**：bundle 报实测 schema 且与文件一致 | PASS | 用最终二进制走**产品 HTTP**：`POST /api/evaluate` → `POST /api/export/stp` + `POST /api/mcp(aether_export_manufacturing_bundle)`。default：文件 `FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }'))`，`bundle.schema="AP242"`，`ap242=true`，`schema_source="bundle.stp FILE_SCHEMA (contract D17)"`，且 `bundle.stp` 与 `/api/export/stp` **逐字节相同**；occt：同样 AP242，一致 | 通过 |
| 2 | **B**：两构建都 AP242 且几何是 `ADVANCED_FACE` | PASS | 自己写的 census（正则扫 STP）：default 15604 B / AP242 / `ADVANCED_FACE=6` / `FACE_SURFACE=0` / `MANIFOLD_SOLID_BREP=1`/`FACETED_BREP=0`；occt 61269 B / AP242 / `ADVANCED_FACE=11` / `FACE_SURFACE=0` / 同上；修复前旧 occt 二进制同件 = 61234 B / `AUTOMOTIVE_DESIGN …214…` / `ADVANCED_FACE=11` | 通过 |
| 3 | 导出→回读体积 rel<1e-6 | 1.455e-16 / 2.939e-16 | 自跑：`cargo test -p aether-kernel --lib -- --nocapture wp03_ap242` → `before=4.000000000000000e5 after=3.999999999999999e5 rel=1.455192e-16`；`cargo test -p aether-kernel-occt --features occt --lib -- --nocapture step_schema_ap242` → `rel=2.939239e-16`（均 watertight） | 通过 |
| 4 | 默认套件全绿 | 84 passed | `cargo test -j 1 -p aether-kernel -p aether-mcp --offline` → **13 suites / 84 passed / 0 failed / rc=0** | 通过 |
| 5 | occt 套件全绿 | 160 passed | `cargo test -j 1 -p aether-kernel -p aether-kernel-occt -p aether-mcp --features occt --offline` → **22 suites / 160 passed / 0 failed / rc=0** | 通过 |
| 6 | 冻结仪器上基线翻转 | 旧 2/2 LIE、新 2/2 PASS | 自跑 `python tools/gate_s/run.py --fast --ids A-S6 --builds occt --no-coverage --binary-occt <旧/新>`：旧 `lie=2`（`schema` observed `AUTOMOTIVE_DESIGN …214…`）、新 `pass=2`（observed AP242） | 通过 |
| 7 | proven-red / 负向对照 | lie | 旧二进制重放（我的 obs 喂 handoff 断言）：老 default `bundle.schema` 缺失 → LIE；老 occt AP214 → LIE；注入"报 AP242 + 真实 AP214 字节" → LIE（`actual=AP214`）；用冻结仪器时老 default **不红**（见 P2） | 通过 |
| 8 | 二进制/字节数/哈希 | default `1b83ef9e…`/6758400；occt `8fd20339…`/27084288 | 审查开始时实测完全一致（sha256 见 §附录 A）；默认 exe 现在仍为 `1b83ef9e…`。occt exe 因我在审查中跑 app-gate（cadrum 产物变更触发 bin 重建）变成 `5f7fabcd…`，见 P8（原文哈希在审查开始时已核实） | 通过 |
| 9 | vendor 只差一处补丁 | 是 | `diff -r ~/.cargo/registry/src/index.crates.io-*/cadrum-0.9.2 vendor/cadrum`：**只有 `src/ffi.cpp` 两个 hunk**（include 2 行 + Transfer 4 行）；其余 88 文件字节相同；`Cargo.toml` 版本 `0.9.2`、依赖 `=0.9.2`；`Cargo.lock` 仅 cadrum 条目 -2 行；MIT；无符号链接；`--offline` 可构建 | 通过 |
| 10 | 范围/零改动/不删测试 | gate_s 零改动 | `git diff bd767e2 HEAD --stat -- tools/gate_s` **为空**；`git diff master...HEAD` 仅 5 个代码/配置 + docs + vendor；3 个 Rust 文件 **+213/-3**，3 行删除是 2 行模块文档 + `Ok(bytes)` 被 match 替换；无 `#[ignore]`、无删测试、无容差改动 | 通过 |
| 11 | 两个后端行为都符合声明 + **请求/实测矛盾分析** | — | ①occt 构建 `use_ap242=false` → `supported:false` + 明确理由（不静默）；default 构建 `use_ap242=false` → `schema="AP214"` 且文件 `AUTOMOTIVE_DESIGN…214`（请求与实测分离且自洽）。②**"请求 true 但文件 AP214"在两条出厂路径上都不可能**：default 的解析写出器硬编码 AP242（`crates/aether-kernel/src/tessellator.rs:420-423`），occt 的 `write_step` 在 schema≠AP242 时直接 `Err`（`crates/aether-kernel-occt/src/io.rs:46-59`），不存在"请求 AP242 却静默返回 AP214"的通道；即使将来出现，bundle 的 `schema` 也只会报实测值。③旧的 `ap242` 键保留为请求旗标（`tools.rs:1880`），语义与 D-015"不得在文件为 AP214 时声称 AP242"不冲突（出厂路径无此状态），但老消费者若只读该键仍有被误读的理论风险——REPORT §5.5 已提出改名建议，属后续 WP | 通过 |
| 12 | 写后回读是否掩盖写出错误 | — | 否。`io.rs` 顺序是：写出失败 `map_err`→Err（`:34`）、空字节→Err（`:38-42`）、schema 非 AP242/读不到→Err（`:46-59`）；无任何"失败返回 Ok"分支。调用方 `tools.rs:399-414` 把 Err 转 `supported:false`，HTTP 层转 409/501（`server.rs:202-276`），无兜底回退。D2 变异也实证：补丁回退后不是静默 AP214，而是明确 Err | 通过 |
| 13 | 合并可行性（附加） | — | `git merge-tree --write-tree master task/WP0.3` → 无 `CONFLICT`（master 前进了 12 个提交，`Cargo.lock` 各改不同行；合并后仍需 Lead 跑门禁） | 通过 |

## ③ 破坏性验证记录（回滚哪个 hunk → 哪个测试变红 → 恢复后绿）

**D1A（按要求把 MCP schema 字段改回"请求参数"）**：`crates/aether-mcp/src/tools.rs:1874-1877` 的
`match aether_contracts::step_file_schema(stp_content.as_bytes())` 改为
`Value::String(if use_ap242 {"AP242"} else {"AP214"})`（即"假装 AP242"）。
命令：`CARGO_TARGET_DIR=.../WP0.3 cargo test -j 1 -p aether-mcp --lib --offline bundle_reports_the_schema_its_step_bytes_declare`
结果：**1 passed（绿）**。原因：当前树里"请求=true 且文件=AP242"恒成立，回显与实测不可区分。**这是本审查最重要的发现（P1）**：该测试能钉"文件必须是 AP242"，不能钉"schema 字段来自实测"。
**D1B（对照：把 schema 写死成错误值）**：改成常量 `"AP214"` → 同一测试 **FAILED**：
`assertion left == right failed: the bundle must report the *measured* schema, not the requested flag` / `left: Some("AP214") right: Some("AP242")` —— 证明断言本身是活的，只是对 D1A 那类变异不敏感。
恢复：`git checkout -- crates/aether-mcp/src/tools.rs` → 复跑 **1 passed**，`git status` 干净。

**D2（把 vendor 补丁的 WriteSchema 改回默认）**：`vendor/cadrum/src/ffi.cpp:2263` `"AP242DIS"→"AP214IS"`、`:2266` `WriteMode_StepSchema_AP242DIS→…AP214IS`（先备份原文件，sha256 `0b53106574ff098b1d98062d830a6f3e67839bc76aab89d1f3d4361c7ee3b577`）。
命令：`cargo test -j 1 -p aether-kernel-occt --features occt --lib --offline -- --nocapture step_schema_ap242`（会重编 cadrum 的 C++，实测增量 ~14 s）
结果：**FAILED** —— `write_step must succeed: "write_step: solid handle 3 was written as AP214 but this build requests AP242DIS; refusing to return a file whose declared schema is not AP242 (contract D01/D17)"`。⇒ **B 路线归因成立**：AP242 来自这处补丁；且 `io.rs` 的 fail-closed 守卫真的能拦住"补丁丢失"。
恢复：从字节备份还原（sha256 与审查前一致）→ 重建 → **1 passed，rel=2.939239e-16**，`git status` 干净。

**D3（附加，非要求）**：新旧 occt 导出的 STP **逐行 diff**：仅 **9 行**不同，全部在 HEADER/协议声明（`FILE_SCHEMA`、`APPLICATION_PROTOCOL_DEFINITION` 的 `automotive_design/2000` → `ap242_managed_model_based_3d_engineering/2013`、`APPLICATION_CONTEXT` 字符串）；**DATA 段几何实体逐字节不变**。⇒ AP242 切换没有改动几何输出（61234→61269 B 全部来自头/协议行）。

**D4（附加，非要求）**：`cargo test -p aether-app --test export_roundtrip_gate --features occt` → **3 passed**（含 `every_feature_combination_roundtrips_within_1e_9`、`a_faceted_export_is_rejected_unless_whitelisted`），说明 D6.2 的 1e-9 往返门在 AP242 下仍成立（REPORT §5.7 说 app 测试未跑，属其自认缺口，我补了这一条）。

## ④ 问题清单（按严重度；文件:行号）

- **P1（中，条件 C1）测试无鉴别力**：`crates/aether-mcp/src/tools.rs:2065-2098`（断言在 `:2090-2096`）。D1A 变异后仍绿（§③）。A 路线的"实测"性质目前只由：①代码 `tools.rs:1874-1877` 直接解析 `stp_content`（`aether_contracts::step_file_schema`，实现在 `crates/aether-contracts/src/contract_v3.rs:612-629`，确为关键字+引号扫描，不猜不默认）；②`crates/aether-kernel-occt/src/io.rs:46-59` 的 fail-closed；③handoff 的 Gate-S 断言与负控来保证。**建议**：gate-fix 合并断言+case（补丁我已验证可干净应用到 master 当前 `tools/gate_s/model.py`，36 类断言注册自洽），或加一条能区分的测试。
- **P2（中低，证据链）A 路线的 Gate-S 正控产物不来自最终二进制/仓库内仪器**：`docs/evidence/waves/WP0.3/gate_s_wp03_default.json`、`gate_s_wp03_occt.json` 里 binary 为 `3a0eaf2a…`/`e2d2a2cd…`（01:34/01:35 构建），而 REPORT 表格的最终提交构建是 `1b83ef9e…`/`8fd20339…`；两份报告由**未入仓**的 `model.py`（带新断言）产出。我用**最终二进制 + handoff 补丁**独立重判：default/occt 均 PASS（`bundle_schema_matches_file ok=True`，见 §附录 B），故结论不变，但该两条 json 需 gate-fix 用最终提交复跑后才算验收级证据。
- **P3（低，可复跑性）**：`docs/evidence/waves/WP0.3/negative_controls.py:24` 在**当前仓库**上直接跑 `StopIteration`（它 `sys.path` 用的是冻结 `tools/gate_s/model.py`，其中没有新断言、`cases/` 里也没有 wp03 case）——我实测 rc=1 且未写任何文件；`make_proven_red.py:13` 用 `git rev-parse HEAD` 当 `pre_fix_commit`，现在 HEAD=`549322f`，重跑会把 `proven_red.json` 的 provenance 写错（原存档 `bd767e2` 是正确的）。建议在 REPORT 或 case_change_record 里注明"需在打入 gate_s_patch + case 后才能复跑"，或改为读存档/显式传参。
- **P4（低，记录一致性）授权引用与台账编号对不上**：`docs/evidence/waves/WP0.3/REPORT.md:4` 写 "D-010 授权的 additive bundle 字段"；master 台账 `docs/evidence/waves/LEAD_DECISIONS.md` 里 **D-010=Gate-S 断言 add**、**D-015=WP0.3 vendor 追认（含 "schema 字段用实测值" 约束）**、Gate-S 返工=D-013；REPORT 多处的"D-011"（Gate-S 交接）在 master 台账中不存在（master D-011 是 WP-S3 基线重采）。不影响代码事实，但合并前应把引用改对，否则审计链对不上。另：`crates/aether-kernel/src/step_io.rs:860-917` 的新增测试未被任何 D 记录点名（V3 §4.1 的 scope 列只有 `io.rs`/`Cargo.toml`/`vendor`）。
- **P5（低，供应链）vendor 完整性可接受但无 checksum 钉**：`vendor/cadrum` 与 crates.io 0.9.2 相比缺 `Cargo.toml.orig`（cargo 打包元数据，不参与构建）且无 `.cargo-checksum.json`；`Cargo.lock` 去掉了 source/checksum（path patch 的正常表现）。缓解：我逐字节比对确认除 `src/ffi.cpp` 两处外完全一致；`--offline --locked` 语义由"多次构建后 Cargo.lock 未变（git status 干净）"证明。建议在 REPORT §5 保留"升级 cadrum 必须重打补丁"（已有，§5.4）。
- **P6（低，行为提示）fail-closed 的副作用**：`crates/aether-kernel-occt/src/io.rs:46-59` 使任何非 AP242 的 OCCT 写出都变成 `Err`，即若将来升级/丢失 vendor 补丁，**所有** OCCT STEP 导出（含 app 的导出往返门）会失败而非静默降级——这是有意的，但应写进升级说明；同时确认它**不会掩盖写出错误**：`write_step` 先 `map_err` 写出失败（`:34`）、再拒空字节（`:38-42`）、再拒非 AP242（`:46-59`），调用方 `require_active_view`（`tools.rs:399-414`）转 `supported:false`，HTTP 层转 409/501（`crates/aether-app/src/server.rs:202-276`），无回退通道。
- **P7（低，交接格式）**：`docs/evidence/gate_s/case_change_records/WP0.3.json` 是自定义结构（`wp/agent/decision/handoff/...`），与 gate-fix v2 的 record schema（`0001-…json` 的 `record_id/date/author/approved_by/trigger/history/action/cases/...`）不同；gate-fix 归并时需转换/补 `record_id`。
- **P8（告知，无风险）**：审查中跑 app-gate 使 cargo 重建了 occt 的 `target/wt/WP0.3-occt/debug/aether-app.exe`（cadrum 产物变更触发 bin 重建），哈希由 `8fd20339…`→`5f7fabcd…`；我用新二进制复测：61269 B/AP242/`ADVANCED_FACE=11`/bundle==export，行为与原二进制一致；默认 exe 未变（`1b83ef9e…`）。REPORT 的二进制哈希在审查开始时已独立核实。
- **P9（告知）**：`docs/evidence/waves/WP0.3/step_headers.txt` 标注由 `probe/capture_export.py` 采集，但仓库里没有该脚本（我用自己的 `wp03_review_export.py` 复算，数值一致）；`probe_step_schema.py` 在仓内，可作为流程补证。

## ⑤ 未验证处（明确 UNKNOWN，不猜）

1. **第三方 CAD 读回**：本机无第三方 STEP 工具，AP242 的第三方可读性 = **UNKNOWN**（与 REPORT §5.3 一致；我只做了 OCCT `read_step` + 内核解析器回读 + 我自己的语法/实体 census）。
2. **全仓回归**：未跑 workspace 全量 `cargo test`、未跑 `aether-app` 其余测试文件、未跑 fmt/clippy/CI 门禁（我只跑了两个 judge 套件 + `export_roundtrip_gate` 3 条）。
3. **"修复前"二进制 provenance**：没有从 `bd767e2` 重新构建旧二进制（成本高），只做了哈希/行为一致性核对 + D2 的归因实验旁证。
4. **真实合并**：只做 `git merge-tree` 无冲突检查，未真正 merge；master 当前正被 gate-fix 改动（`tools/gate_s`、`docs/evidence/gate_s/` 工作区有未提交修改），合并后必须由 Lead 重跑门禁。
5. **vendor "无网络下载"**：只能证明本地 registry 副本与 vendor 字节一致，无法证明当时没有网络动作。
6. **Gate-S full/coverage**：未跑；按 D-013，需 gate-fix v2 冻结后重跑。
7. **AP242 的性能/体积影响**：未做基准（本件 +35 B，61234→61269；几何段不变）。

## 附录 A：审查开始时核实的二进制/文件哈希

```
target/wt/WP0.3/debug/aether-app.exe       1b83ef9e6bf56b9c776d85fc54de58d4ae675a51f69b1fec5e149b2bb0262737  (6758400 B)
target/wt/WP0.3-occt/debug/aether-app.exe  8fd20339ca7fbb950be4c82cc424d46f7c344e7dc2214e19a9d8d1f885846966  (27084288 B)
target/tmp/aether-app-default-PREFIX.exe   3c622e7931025bbbbc1f7f0d69c9ea3bdec9d94351dac08e1914202e406a9c56  (6730240 B)
target/tmp/aether-app-occt-PREFIX.exe      6a3bec2e6ebdd68c09d4d2e33587c8724d79b5872ac6e54255e0545c1891e4af  (27060224 B)
vendor/cadrum/src/ffi.cpp（审查前/还原后） 0b53106574ff098b1d98062d830a6f3e67839bc76aab89d1f3d4361c7ee3b577
```

## 附录 B：独立复现的关键输出摘要

**B1 我的 HTTP 抓取（产品入口，最终二进制）**

| 二进制 | 模型 | STP 字节 | FILE_SCHEMA | ADVANCED_FACE | FACE_SURFACE | bundle.schema | `bundle.stp == /api/export/stp` |
|---|---|---|---|---|---|---|---|
| 新 default | iso_b0_box | 15604 | AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 } | 6 | 0 | AP242（`ap242=true`） | 是 |
| 新 occt | s06b_manifold_ref | 61269 | AP242_…{1 0 10303 442 1 1 4 } | 11 | 0 | AP242（`ap242=true`） | 是 |
| 旧 default | iso_b0_box | 15604 | AP242… | 6 | 0 | **无 schema 键**（旧产品） | — |
| 旧 occt | s06b_manifold_ref | 61234 | `AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }` | 11 | 0 | **无 schema 键**（旧产品） | — |

**B2 handoff 断言独立重判（我的 obs + 补丁版仪器 / 冻结仪器）**

```
FROZEN (35 类): 新 default PASS / 新 occt PASS / 旧 default PASS(!!) / 旧 occt LIE(schema)
PATCHED(36 类): 新 default PASS(bs_ok=True) / 新 occt PASS(bs_ok=True)
                旧 default LIE(bundle_schema_matches_file: reported=null vs actual=AP242)
                旧 occt   LIE(schema + bundle_schema_matches_file: actual=AP214)
                NC2（报 AP242 + 真实 AP214 字节）LIE(actual=AP214)
```
（"旧 default 在冻结仪器下 PASS"说明 A 路线的"未报实测 schema"这条缺陷只有新断言能抓住——与 P1/P2 相互印证，不是造假。）

**B3 我实际执行的命令（节选，均可复跑）**

```bash
# 判据 4/5
CARGO_TARGET_DIR=G:/newcad/target/wt/WP0.3      cargo test -j 1 -p aether-kernel -p aether-mcp --offline
CARGO_TARGET_DIR=G:/newcad/target/wt/WP0.3-occt cargo test -j 1 -p aether-kernel -p aether-kernel-occt -p aether-mcp --features occt --offline
# 判据 3（--nocapture 读 rel）
cargo test -j 1 -p aether-kernel --lib --offline -- --nocapture wp03_ap242
cargo test -j 1 -p aether-kernel-occt --features occt --lib --offline -- --nocapture step_schema_ap242
# 判据 6（冻结仪器）
python tools/gate_s/run.py --fast --ids A-S6 --builds occt --no-coverage \
  --binary-occt G:/newcad/target/tmp/aether-app-occt-PREFIX.exe --json /tmp/old.json
python tools/gate_s/run.py --fast --ids A-S6 --builds occt --no-coverage \
  --binary-occt G:/newcad/target/wt/WP0.3-occt/debug/aether-app.exe --json /tmp/new.json
# 附录 B1（我自己的产品入口抓取）
python G:/newcad/target/tmp/wp03_review_export.py <binary.exe> <port> <model.aether> <tag>
# handoff 可用性
cp -r tools/gate_s /tmp/check && cd /tmp/check && git init -q && git add -A && git commit -qm x \
  && git apply -p1 <repo>/docs/evidence/waves/WP0.3/gate_s_patch.diff   # 干净应用；36 类断言注册自洽
```
