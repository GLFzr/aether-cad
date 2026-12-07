# WP-K9 独立审查报告（全局容差体系，档 3 / register R24）

> **审查者**：独立审查代理（无项目历史记忆，只以仓库证据 + 亲跑 + 破坏性核对为据）
> **日期**：2026-12-07
> **审查对象**：merge commit `95bfa6c`（`merge task/WP-K9 into master`，GitHub 两父：`95bfa6c^1` = master `694b539`、`95bfa6c^2` = 分支 tip `0d4a33e`）
> **代码定稿**：`982f2c0`（`raw/final_tree.txt`；`982f2c0..0d4a33e` 之间 `crates/`、`tools/` **0 diff**，全部为本文件之外的 docs/raw 提交）；分支 base `ac54ed3`；契约基准 `git merge-base 95bfa6c^1 0d4a33e` = `167f7b1`
> **前置满足情况**：WP-K8（`8a4528e`，D-042）在本 merge 的第一父提交里已合并；`ac54ed3` 是其祖先 → 计划 §4.3 的前置条件在合并时成立
> **worktree**：`G:/newcad/.worktrees/lead-master`（master）；主 worktree 已被其它代理切到 `task/WP-X1`，本审所有 git 操作只在该 worktree 进行
> **环境**：`CARGO_TARGET_DIR=G:/newcad/target`（默认/occt 构建）、`G:/newcad/target/analytic`（解析构建）、`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`RUST_TEST_THREADS=1`、`cargo -j 1`
> **红线遵守**：未修改任何产品代码/测试/其它证据文件，未 checkout/reset/stash/rebase，只在 lead-master worktree 的 master 上新增本文件一次提交。

---

## 1. 判定

**通过（有条件）**。V3 §4.3 的判据 `tolerance_propagates_through_boolean` **真实成立**：测试断言的是可核对的传播规则（`max(base,tool) + 1e-9`，非 `min`、非 `a+b`），并且实测证明容差**参与判定**（同一对盒子 `1e-3`/`1e-9` 声明下 `duplicate_operand` 翻转、结果体积差 `2.0 mm³`）；该规则同时挂在**产品句柄路径**（`GeometryKernelTrait::boolean_op` → 快照 `propagated_boolean`），不是"只存字段"。契约**纯追加**（`+262/−0`），改动面全部落在「内核 + 契约 additive + OCCT 接线 + 6 处机械快照字面量」内，默认几何路径代码 0 行改动；本审亲跑的默认/解析两套定向命令全绿。

**但 Lead 签字前必须先勘误 3 项证据/草案错误（均为文档与 Gate-S 草案数据，不涉及产品代码、不推翻判据）**：
1. REPORT/proven_red 引用的传播数字 `5.00000010e-5`/`5.00000020e-5` 是错的，真值 `5.0001e-5`/`5.0002e-5`（`raw/mutation_min_rule.log:23` 自己打印了真值 `5.000100000000e-5`）；
2. Gate-S 草案 5 条里 **case 3/4/5 三条的期望值与冻结驱动语义均不成立**（case 4 的 oracle 与 expect 自相矛盾，case 5 的 `export_bytes_gt` 写法会直接 `TypeError`）；
3. 草案/case_change_record 声称 `evaluate` 的 `json` 记录"冻结驱动尚未实现"——**假**，`tools/gate_s/driver.py:302` 已记录；`case_change_record` 的 case 2 步号 `snapshots/1` 与草案/实测的 step 2 不一致。

---

## 2. 审查对象与基线

| 项 | 值 | 核对 |
|---|---|---|
| WP / 判据 / crate scope | WP-K9，`tolerance_propagates_through_boolean`，scope「内核」 | 计划 `docs/NEXT_ROUND_PLAN_V3.md` §4.3 行逐字一致 |
| 合并 commit | `95bfa6c`（first parent `694b539`，second parent `0d4a33e`） | `git log -1 --format='%H %P'` |
| 分支 tip / 代码定稿 | `0d4a33e` / `982f2c0` | `982f2c0..0d4a33e`：crates/tools 0 diff（只有 docs/raw），故被审代码 = `982f2c0` |
| 分支 base | `ac54ed3`（master 在 W6 派单时 tip） | 是 `95bfa6c^1` 的祖先 |
| 证据包 | `docs/evidence/waves/WP-K9/{REPORT.md,proven_red.json,gate_s_cases_draft.json,fixtures/,raw/×17}` + `docs/evidence/gate_s/case_change_records/WP-K9.json` | 17 份 raw 文件齐全；本审逐份读/算术核对 |
| 契约 | `docs/evidence/T15.0b_contract.md` 文末 Contract v3.7 附录 D20 | `+163`（相对 master 父），`+262/−0`（相对 base，含 K8 的 v3.6） |
| 合并树（HEAD） | `95bfa6c` = 本审复跑树（复跑期间 19:54–20:03 lead-master 的 HEAD 一直未变；本文件提交时 master 已前进到 `aafe823`，仅 WP-I9 follow-up，`git diff 95bfa6c aafe823 -- <全部 K9 相关文件>` = **0 diff**，故复跑结论仍对应被审树） | `git reflog` + 各复跑日志 mtime；见 §5 |

---

## 3. 逐条核对表（对应审查任务 7 项）

| # | 核对项 | 本审证据 | 判定 |
|---|---|---|---|
| 1 | **判据真实性**：断言传播规则、非 min/非相加 | 测试源 `crates/aether-kernel/tests/wp_k9_tolerance.rs:30-108`：显式断言输入 `1e-9`/`5e-5`、`expected = 5e-5 + ANALYTIC_EXACT_TOL_MM`（`abs < 1e-18`）、`> 4.9e-5`（非 min）、`< 5.1e-5`（非相加）、结果 B-Rep **每个**存储顶点 = `expected`、链式 = `expected + 1e-9`；实现 `crates/aether-kernel/src/tolerance.rs:325-328` = `max(...) + ANALYTIC_EXACT_TOL_MM`；句柄路径另测 `2e-9`/`propagated_boolean`（测试 `:218-241`）；本审复跑默认 7 passed、解析 7 passed | **成立**（REPORT 引用值写错，见必修 B1） |
| 2 | **容差参与判定**（不是只存字段） | `boolean_with_tolerance`（`tolerance.rs:1252-1341`）：`decision = max(两操作数决策容差)`，`duplicate = bbox_delta <= decision && volume_delta <= decision * area`；测试同一对相差 `5e-4 mm` 的盒子：`1e-3` → `duplicate_operand=true`、体积 `400000`、warning；`1e-9` → `false`、体积 `400002`，差 `2.0 ± 1e-2 mm³`（测试 `:114-171`，本审复跑通过） | **成立**（该通道未接 DSL/HTTP，见建议 S3） |
| 3 | **proven_red 真实性**：编译红 + 两条破坏性变异 | 红基线：`ac54ed3` 上 `git cat-file -e …/tolerance.rs` = **不存在**、`lib.rs` 无 `pub mod tolerance`（HEAD 才加，`lib.rs:29`）；`raw/proven_red_baseline.log` exit 101、16 个编译错误（E0432/E0433/E0599），是**编译红**且报告如实这样写。变异 A（`.max()`→`.min()`）：`raw/mutation_min_rule.log:22-23` → 7 tests、6 passed/1 failed，panic `expected 5.000100000000e-5, got 2.000000000000e-9`；变异 B（静默缝好）：`raw/mutation_silent_sew_success.log:22` → panic `left: 4, right: 0`（= `gaps_absorbed` 被谎报为 4）；复原后 `raw/green_criterion.log:14` = 7 passed | **成立**；但两份变异日志取自 `24eec56` 而非最终树（行号 57/280 对应 `24eec56`，最终树对应 57/285），见建议 S1 |
| 4 | **诚实性**：fixed/resolved/not_covered 三段齐全、8 项 not_covered 写清、不把 OCCT `accounting=unavailable` 写成已实现 | `REPORT.md` §4：fixed 6 项 / resolved 2 项（含 1 项"部分消解"）/ not_covered **8 项**，逐条与代码对照成立：OCCT 逐实体容差 = 空表 + `note` 点名 `BRep_Tool::Tolerance`（`kernel-occt/src/mesh.rs`）；OCCT 缝合 = `accounting="unavailable: …"`（`kernel-occt/src/lib.rs`）；`BSP_EPS`/`VERTEX_WELD_TOL_MM` 未动（`brep.rs` 全文件 0 diff）；焊后 `exact_brep=None` + `result_representation="triangle_mesh_weld (exact B-Rep not re-coalesced after welding)"`；无 HTTP/MCP 缝合入口（`sew_solid` 在产品 crate 中 0 调用）；Gate-S 未合入（`tools/gate_s/**` 0 行） | **成立**；两处措辞需精确化（建议 S3/S5） |
| 5 | **契约只增不改** | `git diff ac54ed3 HEAD -- docs/evidence/T15.0b_contract.md`：**262 insertions、0 deletions**，单一 hunk `@@ -785,3 +785,265 @@`（= 文件末尾追加：K8 v3.6 99 行 + K9 v3.7 163 行）；`95bfa6c` 相对第一父对契约 +163；base 最后 3 行逐字仍在；D1–D19 与 v3–v3.6 无删改 | **成立** |
| 6 | **越界检查**：改动面是否在 scope + 必要机械改动内；有无偷改 82 件基线/STEP 字节 | `git diff --stat 95bfa6c^1 95bfa6c` = 39 文件：新 `tolerance.rs`(1660)/`contract_v3_7.rs`(254)/3 个测试文件/1 fixture；`kernel-occt/{lib.rs,mesh.rs}` 接线；`assembly/{dfm,fea_lite}.rs`、`mcp/server.rs`、`render/{headless_vlm,visual_diff}.rs` **只加 `tolerances: None`**（6 处字面量、最多 +2 行，纯机械）；`brep.rs`/`exact_brep.rs`/`io.rs`/`selector.rs`/`lang/**`/`tools/**` **0 行**。默认路径不变旁证：126 个测试二进制全绿，含 `catia_volume_regression`、`export_roundtrip_gate`、`industrial_stp_export_verification`、`step_ap242_roundtrip`、`shell_export_honesty` 等 STEP/体积基线二进制（`raw/test_workspace_default.log`） | **无越界**；REPORT "各 +1 行"表述不准（建议 S6） |
| 7 | **两构建复跑** | 见 §5：默认 4 条命令 + 解析 2 条命令，全部 0 failed；`cargo fmt --all -- --check` exit 0 | **通过** |
| 8 | **Gate-S 草案与 case_change_record** | `snapshot_tolerances` 不在 `model.py` 的 `ALL_ASSERTION_TYPES`，`load_cases` 对未知 expect key 直接 `raise ValueError`（`model.py:1486-1493`）→ 草案状态 + 暂不合入**是合理且唯一合规的处理**；但 case 3/4/5 与 case_change_record 有实质性错误（见必修 B2/B3） | **草案流程正确、数据须修** |

---

## 4. 分项结论

### 4.1 判据：真断言、真数字（数字引用除外）

- 传播规则在实现里是**一行可读的规则**（`tolerance.rs:325-328`），测试不是对着常量自证：先断言两个操作数容差分别是 `1e-9`/`5e-5`（`:54-55`），再断言结果等于 `5e-5 + 1e-9`（`:57-61`），再用上下界排除 `min`/相加（`:63-67`），最后断言**结果 B-Rep 的每个存储 `TopoVertex` 容差都等于传播值**（`:81-88`）——字段不是摆设，传播被写回几何记录（`stored_entities_updated > 0`）。
- 链式：第二次布尔 `expected + 1e-9`，且严格大于上一次（`:101-107`），"每操作 +1e-9、不重置"成立。
- 句柄路径（产品真实走的那条）：`HybridGeometryKernel::boolean_op` 里 `set_tolerance_model(handle, propagate_boolean(base, tool))`（`tessellator.rs` diff），测试 `tolerance_propagates_through_the_kernel_boolean_handle` 实测 `2e-9`；产品面 `wp_k9_tolerance_product` 在 `/api/evaluate` 三步快照上实测 `[1e-9, 1e-9, 2e-9]`、末步 `propagated_boolean`。因此"容差传播"在**默认产品路径**可观测，不是测试专用旁路。
- **数字引用错误（必修 B1）**：`REPORT.md:113/116/117/247` 与 `proven_red.json:77/116` 引用 `5.00000010e-5` 和 `5.00000020e-5`。真值 `5e-5 + 1e-9 = 5.0001e-5 = 5.000100000000e-5`，链式 `5.0002e-5`。`raw/mutation_min_rule.log:23` 自己就打印了 `5.000100000000e-5`；测试里 `expected = 5e-5 + ANALYTIC_EXACT_TOL_MM`，故断言本身是对的，只是报告抄错（`5.00000010e-5 = 5e-5 + 1e-12`，与 `max+1e-9` 不符）。这条错误正好击穿 REPORT 卖点"数字对得上"，必须勘误。

### 4.2 容差确实参与判定，但通道是内核级 opt-in（建议 S3）

`boolean_with_tolerance` 的 `duplicate_operand` 决策是真决策：`decision` 取两操作数最大值，`bbox`/`volume_delta` 与 `decision` 比较，**同一对盒子在 `1e-3`/`1e-9` 下行为翻转**（`400000` vs `400002`，差 `2 mm³`，且 coarse 路径带 `warning` 不静默）。`find_gaps`/`sew_solid` 的"按目标容差吸收 + 四计数 + 失败必 warning"也是行为级（见 §6 变异 B）。
需要 Lead 知道的是：该决策通道**没有接 DSL/HTTP**（`boolean_with_tolerance` 全仓仅测试调用），产品面能观测到的只有快照里的报告（`analytic_exact → propagated_boolean`）。REPORT §4 只把"缝合无产品入口"写进 not_covered（#7），未把"容差决策布尔无产品入口"写成同等边界，建议补一句（不构成撒谎，但读者会高估可观测面）。

### 4.3 proven_red：红得诚实，但变异日志的树早于最终树（建议 S1）

- 红基线是**编译红**，报告没有把它包装成行为红，并说明"base 上既没有容差模型、也没有容差状态"。本审静态复核：`ac54ed3` 无 `crates/aether-kernel/src/tolerance.rs`（`git cat-file -e` 失败）、`lib.rs` 无该模块 → 编译红是真实现状，不是改测试造成的。
- 两条变异都精准打在本包要防的作弊上（min 规则 / 静默缝好），且各自只让 1 条测试红、其余 6 条绿——说明测试是**指名断言**而非连锁崩塌。复原后 7 passed。
- **但**：`mutation_min_rule.log` 的 panic 行 `wp_k9_tolerance.rs:57:5` 与 `mutation_silent_sew_success.log` 的 `:280:5` 对应提交 `24eec56` 的测试文件（该 commit 里 line 57 = 传播断言、line 280 = `assert_eq!(refused_report.gaps_absorbed, 0)`）；最终树因 rustfmt 换行，同一断言在 **57 / 285**。即：两份变异日志产生于 `24eec56`，不是 `982f2c0`。变异目标代码在 `24eec56` 与 HEAD 等价（`propagate_boolean` 逐字节相同，缝合断言语义未变），结论可迁移，但严格证据链应重跑或在日志头写明 commit。

### 4.4 诚实边界：8 项 not_covered 都写清了，OCCT 半边没有被冒充

逐条核对（`REPORT.md` §4，行 204-242）：
1. OCCT 逐实体容差不可得 → 代码：`face/edge/vertex_tolerances` 均空 + `note` 点名 `BRep_Tool::Tolerance`（`kernel-occt/src/mesh.rs`）；`occt_owned_body_reports_precision_confusion` 本审复跑通过。
2. OCCT 缝合逐缝记账不可得 → `accounting="unavailable: …"`；**没有**写"已实现"。
3. 自适应/装配公差链不做 → 全仓无相关代码。
4. NURBS 专用容差不做 → `NurbsPatch` 走同一默认路径，无专门代码/测试。
5. `BSP_EPS`/`VERTEX_WELD_TOL_MM` 未容差驱动 → `brep.rs` 0 diff。
6. 缝合后精确 B-Rep 不重合并 → 焊后 `exact_brep=None` + `result_representation` 明写"not re-coalesced after welding"。
7. 无 HTTP/MCP 缝合入口 → 产品 crate grep 0 调用。
8. Gate-S 语料未合入 → `tools/gate_s/**` 0 行，草案另附。
未发现把 OCCT 能力说成已实现的痕迹。两处措辞需精确化（建议 S5）："报告 `accounting=unavailable` 而非填 0"——实现里四个计数**确实填了 0**（结构体必填），诚实性由 `accounting` 字段承担；应写成"计数为 0 但 `accounting` 声明不可用"。

### 4.5 契约：纯追加成立；正文数字自相矛盾（建议 S4）

`+262/−0`、单 hunk 末尾追加、base 末行保留、D1–D19 无删改 —— "只增不改"成立。D20 正文与 `contract_v3_7.rs` 的 9 个字段、`validate()`（有限/`>0`/`<=1.0 mm`/`max_entity` 等于实际最大值/`sealed` 不得带 warning 与超目标残差）都对得上。
瑕疵：`T15.0b_contract.md:904` 写"四字段报告"、`:908` 写"快照 `tolerances` 五键恒在"，测试名 `tolerance_report_carries_the_frozen_five_key_shape`（`contract_v3_7.rs:150`）实际断言 **9 个键**；REPORT 写"九键"是对的。契约是冻结物，内部数字应统一（改测试名或改文字皆可，只增不改原则下建议以"勘误"方式在附录内说明）。

### 4.6 越界：无。默认路径的证据链

- **代码级**：`95bfa6c` 合并进来的 39 个文件里没有任何默认几何算法文件（`brep.rs`/`exact_brep.rs`/`io.rs`/`selector.rs`/`evaluator.rs` 全 0 diff）；toleration 只新增旁路 map 与快照字段；6 处 `tolerances: None` 是合成快照字面量（不描述几何结果）。
- **行为级**：默认套件 126 二进制 / 762 passed 含 STEP/体积/CATIA 回归类二进制；解析套件 81 二进制 / 423 passed。本审抽读 `raw/test_workspace_default.log` 的 `catia_volume_regression`、`export_roundtrip_gate`、`industrial_stp_export_verification`、`step_ap242_roundtrip`、`shell_export_honesty` 均为 `ok`（全日志 0 `FAILED`/`error`）。
- 8 项 not_covered 第 5 条明确"不改 BSP_EPS/焊接口径，因为会改 82 件基线与 STEP 字节"——与 0 diff 一致。
- 小瑕：REPORT §2.5 写 5 个文件"各 +1 行"，实际 6 处字面量/最多 +2 行（`mcp/server.rs` 2 处）；`aether-mcp/src/server.rs | 2 +` 见 merge stat。

### 4.7 Gate-S 草案：流程正确，但这版草案不能给 gate-fix 直接合并

流程面：`snapshot_tolerances` 是**新断言类型**，`load_cases` 对未知 expect key **raise**（`model.py:1486-1493`），所以"声明 draft、请求 instrumentation、暂不落盘"是唯一合规路径；`load_cases` 也会拒绝没有任何可执行断言的 case。`no_stale_state`/`export_bytes_gt`/`mcp` 都在冻结语义表里。**这部分处理正确。**
数据面（必修 B2/B3）：
- **case 3（`WP-K9-R24-occt-body-tolerance`，`:102`）**：模型 `docs/evidence/deep_test/models/iso_b0_box.aether` 是**普通 box**；WP-K5 之后 `occt`/`default` 是**同一产品构建**（`driver.py:24-31`），而普通 box 按句柄归属是 analytic-owned → 实测 `analytic_exact / 1e-9 / note=null`（`wp_k9_tolerance_product.rs:151 box_stays_analytic_owned_in_the_occt_build`，本审默认构建复跑通过）。草案却期望 `1e-7 / occt_default / note_present=true` → **若合入必红**。要测 OCCT 体级报告应改用真 OCCT-owned 体（如产品测试的 fillet 模型）。
- **case 4（`:141`）**：期望 pocket fixture `step 2` 为 `occt_default`，但同一 fixture 在全绿的产品测试里 `step 2 = propagated_boolean / 2e-9`（`shipped_pocket_fixture_reports_the_boolean_rule`，两种构建都跑，本审默认构建 6 passed 含它）→ 必红；且该 case 的 `oracle` 自己写的是"box/结果仍 analytic-owned → analytic_exact"，与 `expect` **自相矛盾**。另外 `no_stale_state` 的冻结语义是"**失败的** evaluate 不得返回旧快照"（`model.py:771-777`），本 case 两步骤都是 200 成功、无 `must_fail`/`failure_step`，用它表达"无继承状态"是语义误用。
- **case 5（`:177`）**：三个问题叠加 —— ①`export_bytes_gt` 在冻结模型里是**标量字节阈值**（`model.py:688-694` 直接 `int(spec)`），草案写成 `{"channel": "step", "bytes": 1000}`，`int(dict)` 会抛 `TypeError`；②通道 kind 由 `export_kind`/`representation_export` 选、STEP 的 kind 是 `"stp"`，且必须有 `{"op":"export","kind":"stp"}` 步骤，草案两步只有 `evaluate` + `mcp`，`export_text(obs,"stp")` 取不到字节；③模型 `iso_b0_box` 是 200×150×25 = **750000 mm³**，草案期望 `volume_expect 400000`（那是产品测试里 100×80×50 的数）→ 即便 `export_bytes_gt` 修好也必红。
- **case_change_record 与草案不一致**：record `:34` 写 `snapshots/1` 期望 `2e-9`，草案 `${step:2}`、产品测试 `[1e-9,1e-9,2e-9]` 的末步是 **step 2** → record 步号错。
- **instrument 请求错误（必修 B3）**：草案 `:19` 与 record `:71-72` 称 `evaluate` 的 `json` 记录"仍未实现、与 WP-D5/D6 共享依赖"——**假**：`driver.py:302` 早已 `record["json"] = json.loads(...)`；而 WP-D5 的 record 原话是"evaluate already records both, http does not"（`WP-D5.json:71-72`）。所以本包**只需要**一个新断言 `snapshot_tolerances`，不需要任何 driver 改动。

---

## 5. 本审实测复跑（原文）

命令环境：`export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"; TMP/TEMP='G:\newcad\target\tmp'; OCCT_ROOT=…occt-8_0_1_rev4…; RUST_TEST_THREADS=1; CARGO_TARGET_DIR=G:/newcad/target; cargo -j 1`；在 `.worktrees/lead-master`（复跑时 HEAD = `95bfa6c`；日志 mtime 19:55–20:03 与 `git reflog` 对得上）。日志留在 `G:/newcad/target/tmp/rev-k9/`（不入库）。

| # | 命令 | 实测（日志原文末行） | 结论 |
|---|---|---|---|
| 1 | `cargo test -j 1 -p aether-kernel --test wp_k9_tolerance` | `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` | **PASS**（与报告 7 passed 一致） |
| 2 | `cargo test -j 1 -p aether-kernel --lib tolerance` | `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out` | **PASS**（9 条 K9 + 1 条既有 `profile2d` 过滤命中，与报告口径一致） |
| 3 | `cargo test -j 1 -p aether-contracts` | 二进制：`contract_v3` 13 passed、`contract_v3_2` 3 passed、**`contract_v3_7` 6 passed**、lib/doctests 0；合计 22 passed / 0 failed | **PASS** |
| 4 | `cargo test -j 1 -p aether-app --test wp_k9_tolerance_product` | `test result: ok. 6 passed; 0 failed; …`（含 `box_stays_analytic_owned_in_the_occt_build`、`occt_owned_body_reports_precision_confusion`、`shipped_pocket_fixture_reports_the_boolean_rule`） | **PASS** |
| 5 | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-kernel --no-default-features --test wp_k9_tolerance` | `test result: ok. 7 passed; 0 failed; …` | **PASS**（解析构建） |
| 6 | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-app --no-default-features --test wp_k9_tolerance_product` | `test result: ok. 4 passed; 0 failed; …` | **PASS**（2 条 `#[cfg(feature="occt")]` 按设计不编译，与报告一致） |
| 7 | `cargo fmt --all -- --check` | 无输出，`FMT_EXIT=0` | **PASS** |

**套件算术核对（读 raw，不重跑）**：`raw/test_workspace_default.log` 126 个 `test result: ok.`、合计 **762 passed / 0 failed / 0 ignored**、0 处 `FAILED`/`error`；`raw/test_analytic.log` 81 个二进制、合计 **423 passed / 0 failed**。与 REPORT §3.6 数字一致。测试计数：`982f2c0` 为 762、`ac54ed3` 为 726（`git grep '#[test]'`），差 +36 = 本包 28 条 + K8 带进 8 条，与报告一致；本包 4 个文件 `9+7+6+6=28` 条，无不合理 `#[ignore]`。

---

## 6. 红证据与变异核对表

| 项 | 报告声称 | 本审核对 | 结论 |
|---|---|---|---|
| 红基线 `ac54ed3` | 编译红：`tolerance` 模块不存在 | `git cat-file -e ac54ed3:…/tolerance.rs` 失败；`lib.rs` 无模块；`raw/proven_red_baseline.log` exit 101、16 errors（E0432/E0433/E0599） | **成立**（编译红，报告已如实标注，未冒充行为红） |
| 变异 A `min` 规则 | 改 `.max()`→`.min()` → 判据测试红 | `raw/mutation_min_rule.log:22-23`：`tolerance_propagates_through_boolean` FAILED，`expected 5.000100000000e-5, got 2.000000000000e-9`；其余 6 绿；复原 `green_criterion.log` 7 passed | **成立**（日志取自 `24eec56`，见建议 S1） |
| 变异 B 静默缝好 | 未吸收仍报 absorbed=found/sealed → 缝合测试红 | `raw/mutation_silent_sew_success.log:22`：`sew_reports_absorbed_remaining_and_max_residual` panic `left: 4, right: 0`（正是 `assert_eq!(refused_report.gaps_absorbed, 0)` 的实测值）；其余 6 绿 | **成立**（同上，行号 280↔最终树 285） |
| 复原 | 两处 `git checkout HEAD -- <file>` 后复绿 | `raw/green_criterion.log` 7 passed / exit 0；工作树最终 `git status` 干净 | **成立**（本审未改代码，未重放） |

---

## 7. 阻塞项

### 【必修】（Lead 签字前必须修正；均为证据/草案，不涉及产品代码）

- **B1｜REPORT/proven_red 的传播数字错误（6 处）**：真值 `5e-5+1e-9 = 5.0001e-5`（链式 `5.0002e-5`），报告写 `5.00000010e-5`/`5.00000020e-5`（等于 `5e-5+1e-12`）。位置：`REPORT.md:113`、`:116`、`:117`、`:247`；`proven_red.json:77`、`:116`。`raw/mutation_min_rule.log:23` 与测试源码 `expected = 5e-5 + ANALYTIC_EXACT_TOL_MM` 均指向真值。修法：把这 6 处改为 `5.0001e-5`/`5.0002e-5`（或 `5.000100000000e-5`/`5.000200000000e-5`），并顺手核对 §3.1 的 `abs 误差 < 1e-18` 说法（测试确实用 `< 1e-18`，无需改）。
- **B2｜Gate-S 草案 case 3/4/5 与 case_change_record 必须修正后才可交 gate-fix**：
  - case 3（草案 `:102-139`）：普通 box 在 occt/default 构建是 `analytic_exact 1e-9`（产品测试 `:151` 实测），期望 `1e-7/occt_default` 必红；应改用真 OCCT-owned 体（fillet）或删除。
  - case 4（草案 `:141-175`）：pocket fixture `step 2` 实测 `propagated_boolean 2e-9`（产品测试 `:205`），期望 `occt_default` 必红；且其 `oracle` 与 `expect` 自相矛盾；`no_stale_state` 语义是"失败 evaluate 不得返回旧快照"（`model.py:771-777`），不能用于成功序列。
  - case 5（草案 `:177-212`）：`export_bytes_gt` 必须是标量（`model.py:688-694` 的 `int(spec)`，dict 会 `TypeError`）、STEP kind 是 `"stp"` 且需要 `{"op":"export","kind":"stp"}` 步骤；`iso_b0_box` 实为 200×150×25=750000 mm³，`volume_expect 400000` 也错。
  - `case_change_record` `:34`：`snapshots/1` → 应为 **`snapshots/2`**（草案 `:78` 与产品实测均 step 2）。
- **B3｜"`evaluate` 的 `json` 记录未实现"是错误陈述**：草案 `:19` 与 record `:71-72` 必须改为"只需新增断言 `snapshot_tolerances`；`evaluate` 的 `json` 已由 `driver.py:302` 记录（WP-D5 亦注 evaluate 已有）"。否则 gate-fix 会去实现一个已经存在的字段。

### 【建议】

- **S1｜变异日志的树早于最终树**：两份 mutation 日志的行号（57/280）对应 `24eec56`，最终树同一断言在 57/285。目标代码语义未变，但建议在 `982f2c0` 重跑两条变异（或至少在日志头写 `TREE=`），使"最终树上的破坏性验证"可复现。
- **S2｜OCCT `sew_solid`/`tolerance_report` 无运行时测试**：`kernel-occt/src/lib.rs` 两个新实现只被编译（产品测试只覆盖快照），`AutoKernel::tolerance_report`/`sew_solid` 的路由也无测试。REPORT fixed #5 说"OCCT 侧 `cadrum::Solid::sew` 真接线"——接线属实（编译通过+代码可读），但"能工作"未被任何测试固定。建议补一条（含无 occt 时显式拒绝的对照），或在 REPORT 写明"OCCT 缝合仅编译验证"。
- **S3｜`boolean_with_tolerance` 无产品入口，未列入 not_covered**：全仓只有测试调用；产品面只能看到报告、看不到"容差决策布尔"。建议在 §4 not_covered 加一条（与 #7 缝合入口并列），避免读者把"参与判定"误读为"DSL 可用"。
- **S4｜契约正文数字自相矛盾**：`T15.0b_contract.md:904`"四字段报告"、`:908`"快照 `tolerances` 五键恒在"、测试名 `…frozen_five_key_shape`（`contract_v3_7.rs:150`）实际冻结 **9 键**（REPORT 写"九键"正确）。建议以附录勘误方式统一为 9，或改测试名。
- **S5｜OCCT 缝合措辞**："报告 `accounting="unavailable"` 而非填 0"——实现里 `gaps_found/absorbed/remaining/max_residual` **确实填 0**（结构体必填），诚实性由 `accounting` 字符串承担。建议改成"四项计数为 0 但 `accounting` 声明其不可用（不是'没有缝'）"，与 `SewReportContract` 文档一致。
- **S6｜"各 +1 行"**：实际 6 处字面量/5 文件，`aether-mcp/src/server.rs` 是 +2 行（两个快照字面量）。改为"6 处字面量、各 +1~2 行"。
- **S7｜§1 现状表述**："全仓只有两处几何容差"遗漏了 base 上已存在的 `FacetTolerance`/`FacetToleranceReport` 机制与 `EXACT_TESSELLATION_CHORD_TOL_MM = 0.05`（A07）、以及 `profile2d` 的弦差容差（base 上 96 个 rs 文件出现 tolerance 字样）。它们是"面片/弦差"口径而非"实体容差"，但措辞应限定为"没有挂在实体/边上的、随操作传播的容差"。
- **S8｜clippy 原始日志只有 4 行**（构建脚本 warning + Checking contracts + Finished + EXIT=0），是尾部摘录，无法证明 `--workspace --all-targets` 的范围；本审未复跑 clippy（成本/与其它构建抢 target 锁）。建议保留完整日志，或由 Lead 门禁自行跑一次。

---

## 8. 未验证处（本审未做/做不了）

1. **未复跑全量 `cargo test -j 1 --workspace`（762）与解析全量（423）**：以 raw 日志算术核对（126/762/0/0 与 81/423/0）+ 4 条默认定向命令 + 2 条解析定向命令代替；代码树等价性已用 git 证明（`982f2c0..0d4a33e` crates 0 diff；`95bfa6c` 的 K9 代码 = `982f2c0`）。
2. **未重放红基线与两条破坏性变异**：重放需要临时改产品源码，超出本审"只写 REVIEW.md"的红线；改为核源码存在性与日志内容（行号、断言文本、复原日志）。
3. **clippy 未复跑**（见 S8）。
4. **未运行 Gate-S**（语料未合入、`snapshot_tolerances` 未实现）；只按 `model.py` 冻结语义做静态核对。
5. **OCCT 缝合运行时行为未验证**（无测试、无产品入口；见 S2）。
6. **82 件装配基线/STEP 字节未逐字节比对**：本审能证明的是"默认几何路径 0 行代码改动 + 126 个含 STEP/体积基线的测试二进制全绿"，不是对 82 件基线文件的独立哈希比对。

---

## 9. 结论

- **判据**：`tolerance_propagates_through_boolean` **通过**，且是行为级通过——`max(base,tool)+1e-9` 规则有数字（真值 `5.0001e-5`，链式 `5.0002e-5`）、有几何落点（结果 B-Rep 存储字段）、有产品落点（`/api/evaluate` 快照 `propagated_boolean`），`min`/静默缝好两种作弊都被指名测试打红。容差确实参与判定（`1e-3` vs `1e-9` 声明下 `duplicate_operand` 翻转、体积差 `2 mm³`）。
- **实现**：无越界；契约纯追加（`+262/−0`）；默认路径未动（`brep.rs`/`exact_brep.rs`/`io.rs` 0 diff，762 全绿含 STEP/体积基线）；两构建本审亲跑 6 条命令 + fmt 全绿。
- **诚实性**：fixed/resolved/not_covered 三段齐全，8 项 not_covered 与代码逐条对得上，OCCT 的"逐实体容差不可得/逐缝记账不可得/`accounting=unavailable`"没有被冒充成已实现。
- **条件**：必修 B1（REPORT/proven_red 6 处数字）、B2（Gate-S 草案 case 3/4/5 + record 步号）、B3（`json` 记录的错误声明）修完、REPORT 勘误后，本包可签字；三项均不触及产品代码，不影响判据成立性。

**结论：通过（有条件）—— 判据成立、实现可核；证据包与 Gate-S 草案须按 §7【必修】勘误后方可作为 Lead 签字依据。**
