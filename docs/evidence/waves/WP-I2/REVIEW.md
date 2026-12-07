# WP-I2 独立审查

> 审查者：`rev-i2`（独立审查代理，无实现记忆；只读代码 + 复跑 + 证据核对）
> 日期：2026-12-07 18:17–19:05（+08:00）
> 审查对象：`task/WP-I2` 合并提交 **`b659d03`**（parents `26bde6c` + `bbe04bb`；分支 10 个 commit，+7804/−16）
> 声明基线：`60db96a`（已验证是首个实现提交 `4c7ff73` 的祖先）
> 审查时 master：**`875d667`**。审查期间 master 从 `3f463bf` 前进到 `ae127a2`、`875d667`；这些提交只改 Gate/OCCT 测试门控与 `.gitattributes`，**未触及 WP-I2 逻辑**：`git diff b659d03..HEAD -- <10 个 WP-I2 产品/测试文件>` 为空；唯一共享文件 `aether-mcp/src/tools.rs` 被 WP-D6 追加导入工具，diff 中删除行不含 `tolerance/pmi`（已核对）。
> 复跑环境：`CARGO_TARGET_DIR=G:/newcad/target`（产品级 analytic 复跑用 `G:/newcad/target/analytic`）、`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`cargo -j 1`、`RUST_TEST_THREADS=1`。
> 红线遵守：**未改任何产品代码/测试/其它证据**；只新增本文件。临时探针脚本/日志在 `target/tmp/`（已被 `.gitignore` 忽略）。
> 背景：审查期间 master 上有一个后台门禁（W6/W6b）在跑，按要求等待其 `TESTNAME_NEW_ANALYTIC=` 出现后才开始跑 cargo；W6b 自身仍红（`TEST_ANALYTIC=101`，`aether-kernel-occt` 测试门控所致），Lead 已告知该红与本 WP 无关，本报告不把它当作 WP-I2 证据。
> **第二轮复审（2026-12-07 20:15–20:45）：B1–B5 修复已合入 master `1550024`；复审通过，结论转「可信」——见 §6/§7。复审期间 master 继续前进（`bda7e45`、`9844e95`，均为 WP-K8 证据合并；`git diff 1550024 <HEAD> -- <WP-I2 产品/测试/证据文件>` 为空，WP-I2 文件未变）。**

---

## 1. 审查对象与基线

| 项 | 值 | 核对 |
|---|---|---|
| 合并提交 | `b659d03` = `26bde6c`（master）+ `bbe04bb`（task/WP-I2 tip） | `git log --format='%h %p'` 一致 |
| 分支规模 | 10 commit / 30 文件 / +7804 −16 | `git show --stat b659d03` 一致 |
| 声明基线 | master `60db96a`（"dimensioned 2D drawing … WP-D4"） | `git merge-base --is-ancestor 60db96a 4c7ff73` 成立 |
| 计划判据（V3:157） | `tolerance_participates_in_dfm`、`step_pmi_entities_count`；scope = 契约 + 内核 + 图纸 | `docs/NEXT_ROUND_PLAN_V3.md:157` 逐字一致 |
| 证据目录 | `docs/evidence/waves/WP-I2/`（REPORT、proven_red、gate_s 草案、product_*、acceptance_*、clippy/fmt） | 16 个文件，`git ls-tree b659d03` 与工作区一致 |
| Gate-S 变更记录 | `docs/evidence/gate_s/case_change_records/WP-I2.json` | 与 `gate_s_case_draft.json` 内容逐字段一致（见 §2-#12） |
| 契约 | 分支相对其并入的 master `git diff 26bde6c bbe04bb -- crates/aether-contracts docs/evidence/T15.0b_contract.md` = **空** | 成立；`T15.0b_contract.md` 的 +108 行来自其他 WP 的 master 侧提交 |

结论：对象、基线、改动面与 REPORT §1/§4 的描述一致；**没有改动契约**，也没有改既有测试（新增 `#[test]` 34 条、删除 `#[test]`/`#[ignore]` 0 条，均有 diff 复核）。

---

## 2. 逐条核对表（声明 → 证据位置 → 判定）

| # | 审查点 | 声明 | 证据位置 | 判定 |
|---|---|---|---|---|
| 1 | **判据①真实性：`tolerance_participates_in_dfm`** | 窄公差 → DFM 结论改变；宽/无公差 → 无发现 | `crates/aether-mcp/tests/wp_i2_tolerance_pmi.rs:72`（产品 dispatcher）；`crates/aether-assembly/tests/wp_i2_tolerance.rs:21`；`crates/aether-assembly/src/dfm.rs:131`（`audit_tolerance_feasibility`，band vs `ToleranceCapability`）、`:214`（`audit_part_with_tolerances` 合并进 `violations`） | **成立**。测试同时断言 `±0.001 → 1 条 DFM-TOL-002(ERROR)`、`±0.2 → 0 条`、无公差 → `tolerance_count=0`；这正是"公差改变 → 判定改变"，不是"存字段"。`violation_count` 确实包含公差发现（产品复跑见 §3-3）。 |
| 2 | **判据①补充：间隙/检验表** | `worst_case_clearance` 消费同一快照；检验表按带宽给方法 | `crates/aether-assembly/src/tolerance.rs:80`（算术 worst-case，显式拒绝未声明公差的贡献）、`:220`（`inspection_plan`）；MCP 测试 `:144/:203` | **成立**。min −0.025 / max +0.045 mm、`interference_possible=true` 与测试断言一致；未声明公差的贡献被 `Err` 拒绝而不是当 0。 |
| 3 | **判据②真实性：`step_pmi_entities_count`** | AP242 STEP 里出现可数、与参数/GD&T 对应的 PMI 实体，值可读回 | `crates/aether-mcp/tests/wp_i2_tolerance_pmi.rs:240`；`crates/aether-kernel/tests/wp_i2_tolerance_pmi.rs:57`；`docs/evidence/waves/WP-I2/product_pmi_export.stp:343-346`；`census_step_pmi`（`step_io.rs:1272`，按 `= ENTITY(` 定义计数） | **部分成立**。实体确实存在：对提交的 `.stp` 实测 `DIMENSIONAL_SIZE_WITH_PATH=1 / GEOMETRIC_TOLERANCE=1 / DATUM_FEATURE=1`，我按同模型在 analytic 构建重导出的文件与提交产物**逐字节相同（仅 CRLF 差异）**；`DIMENSIONAL_SIZE_WITH_PATH` 的 24.0/+0.021/−0.021 能解析回读；无公差模型 0 实体；AP214 被拒。**但 `GEOMETRIC_TOLERANCE` 引用了一个不存在的实体 `#336`（见 B1），GD&T 公差带数值回读为 0.0**，所以"可读回"对 GD&T 不成立。 |
| 4 | **proven_red：红基线早于实现** | 基线 `60db96a`；探针只用 master 已有入口 | `git log b659d03^1..b659d03^2`；`docs/evidence/waves/WP-I2/baseline_probe_{mcp,kernel}.rs`；`proven_red.json:17,43,67,96` | **成立（结构性可证）**。60db96a 是 4c7ff73 的祖先；且 60db96a 的 `dfm.rs` 中 `tolerance` 出现 0 次、`step_io.rs` 无 `attach_ap242_pmi`、`DimensionSeed` 无 tolerance 字段 → 三条探针在基线上必然红。探针只用了当时已存在的 `dispatch_mcp_tool`/bundle 导出/`DimensionSeed::parameter`（已用 `git show 60db96a:…` 核对）。 |
| 5 | **proven_red：日志与叙述一致** | 红基线原始日志留档 | `proven_red.json:46`、`:70`（`proven_red_baseline_mcp_60db96a.log`）、`:99`（`…_kernel_60db96a.log`）、REPORT`:67`、case_change_record`:50` | **不成立（B2）**。这两个日志**从未入库**：`git log --all -- 'docs/evidence/waves/WP-I2/*.log'` 为空；`git ls-tree b659d03 docs/evidence/waves/WP-I2/` 的 16 个文件里没有 `.log`；磁盘上 `.worktrees/` 与 `target/` 下也搜不到 `proven_red_baseline*`（基线 worktree `.worktrees/WP-I2-red` 已不存在）。 |
| 6 | **数字可复算（PMI/DFM/误差）** | 3 个 PMI 实体；DFM 1 条 DFM-TOL-002；min/max −0.025/+0.045 | 提交的 `product_pmi_export.stp`（grep 1/1/1、AP242）、`product_dfm_payload.json`（violation_count=1、tolerance_count=1）、测试断言 | **成立**（PMI/DFM/间隙数字全部对上；产品面复跑见 §3-3）。文件字节数 15,909 B / 11,870 B 与 **git blob** 一致；Windows 工作区因 `core.autocrlf=true` 检出为 16,257/14,028 B（见 B5 备注）。 |
| 7 | **数字可复算（套件）** | 3-crate 52 块/261 passed；`-p assembly -p app` 29 二进制/210 passed；5-crate 82 块/519 passed | `acceptance_required_suite_final.txt`、`acceptance_app_asm_suite_final.txt`、REPORT`:54/:55/:86` | **部分成立**。3-crate：我按日志复算 = 52 个 result 块 / **261 passed / 0 failed** ✓。`app_asm`：日志实际 = 28 个测试二进制 + 2 个 doc-test 块 / **214 passed / 0 failed**，REPORT 写 "29 二进制 / 210 passed" ✗（B5）。5-crate 的 **519 passed 无任何 raw 证据**：`wp_i2_postmerge.log` 未入库，且 261+214=475≠519，无法复算（B2）。两条 pre-existing 回归已恢复：我在 875d667 上复跑 `chamfer_volume_change_sign_is_correct` 与 `mcp_decompile_reports_lossy` 均 ok。 |
| 8 | **诚实性：fixed/resolved/not_covered 三段** | `fixed=1/1`、`resolved=0`、`not_covered=1` | REPORT`:9` | **形式成立、口径有争议（B3）**。三段齐全；但 `fixed=1/1` 的三处边界未计入：① 图纸通道只有 MCP bundle 带公差，**HTTP `/api/export/drawing_dxf` 不带**（REPORT §5-2 已披露、但 §1.1/§2 的"参与图纸"未限定通道）；② M09 的 why 点名的"公差传播"未交付（§5-4 已披露），未计入 `not_covered`；③ GD&T 只写实体、不校验 kind/datum（见 #9）。 |
| 9 | **诚实性：公差/GD&T 覆盖边界** | "AP242 PMI 是可识别子集，不是完整语义图" | REPORT`:88`（§5-1）、`:32`（§1.2）、`crates/aether-lang/src/tolerance.rs:375`（`pmi_from_module`） | **部分成立（B3）**。§5-1 已披露 `target_face_ids` 为空、无 `TOLERANCE_ZONE`/`SHAPE_ASPECT`、无 datum reference frame、AETHER PMI profile。**未写清**的三点：① `@geometric_tolerance(kind="任意字符串")` 不做 GD&T 白名单校验，任意字符串都会写成 `GEOMETRIC_TOLERANCE('X',…)`（"只存不校验"）；② datum 引用只拼进 description 字符串（`KIND\|datums:A`），不解析、不校验对应 `@datum` 是否存在；③ **角度公差**能被模型接受并进检验表，但 DFM 与 STEP dimensional-size 都只处理 `Linear`（`dfm.rs:138`、`tolerance.rs:355`），静默跳过、无 warning。 |
| 10 | **契约与 D4/D15** | 契约零改动、无需 D-0xx；D16 #19 引用正确 | `docs/evidence/T15.0b_contract.md`（D15、D16 #19、D15.1）；分支 diff 为空 | **成立**。`attach_ap242_pmi` 放在导出层与 D16 #19（`write_step` 无 PMI 通道）一致；D4（shell）与本 WP 无交集；D15.1 只约束 `apply_fillet` 部分成功，本 WP 无该类路径。最接近"部分成功"的三处：PMI `ignored_tags`（结构化披露在导出 payload）、worst-case 未声明公差（显式 `Err`）、DFM 角度公差（**静默跳过**，建议补 warning/披露）。 |
| 11 | **Gate-S 草案 schema** | 断言类型/用例结构符合 `tools/gate_s` | `gate_s_case_draft.json:11-121`；`tools/gate_s/model.py:56`（`violation_count`）、`:59`（`step_contains`）、`:1033`（`check_violation_count` 支持 int 期望）、`:1086`（`check_step_contains` 支持 list 子串）；`driver.py` 支持 `op:"mcp"` | **成立（B4 为覆盖建议）**。`assertion_types_used = [step_contains, violation_count]` 都是既有类型；`step_contains` 用 list 形式被 `check_step_contains` 明确支持；`violation_count: 1` 是 int 形式，被支持；`op:evaluate/export/mcp`、`build:analytic`、`class:M` 合法。两条用例在我的产品面复跑中都能 PASS（§3-3）。修改/新增的理由（任务动作 3"无公差 → 无 PMI"与旧用例矛盾）成立，且新断言比旧断言更严（要求参数名/GD&T/基准对应）。 |
| 12 | **case_change_record 一致性** | 草案与记录一致、未越权改 `tools/gate_s` | `docs/evidence/gate_s/case_change_records/WP-I2.json`；`git diff 26bde6c bbe04bb -- tools/gate_s` = 空 | **成立（B2/B4 为记录缺口）**。用脚本逐字段比对：old/new steps+expect 与 record 的 original/replacement 完全相同，新增 case spec 与 record `new_cases[0].spec` 完全相同；`approved_by` 写明 pending（诚实）；`tools/gate_s/**` 零改动。缺口：record 的 replacement 只含 steps/expect，缺 `register_ids/title/oracle`（草稿里有）；`baseline_red` 指向的基线日志不存在（B2）。 |

---

## 3. 实测复跑

环境变量（每条命令前导出）：`PATH=/c/Users/zsfzr/.cargo/bin:$PATH`、`TMP=G:\newcad\target\tmp`、`TEMP=$TMP`、`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`RUST_TEST_THREADS=1`、`CARGO_TARGET_DIR=G:/newcad/target`；全部 `cargo -j 1`。

### 3-1 WP-I2 测试文件（analytic 配置）
`aether-mcp`/`aether-kernel` 的 `occt` 是 opt-in feature，默认不启用（`crates/aether-mcp/Cargo.toml:14`、`crates/aether-kernel/Cargo.toml:11,17`），因此下列命令就是解析内核（analytic）配置：

| 命令 | 结果原文 |
|---|---|
| `cargo test -j 1 -p aether-mcp --test wp_i2_tolerance_pmi` | `running 6 tests … test result: ok. 6 passed; 0 failed; 0 ignored; … finished in 0.02s`（exit 0） |
| `cargo test -j 1 -p aether-kernel --test wp_i2_tolerance_pmi` | `5 passed; 0 failed`（exit 0） |
| `cargo test -j 1 -p aether-assembly --test wp_i2_tolerance` | `4 passed; 0 failed`（exit 0） |
| `cargo test -j 1 -p aether-lang --lib tolerance::tests` | `13 passed; 0 failed; 11 filtered out`（exit 0） |
| `cargo test -j 1 -p aether-assembly --lib tolerance::tests` | `6 passed; 0 failed; 56 filtered out`（exit 0） |

合计 **34/34 passed、0 failed**，与 REPORT 宣称的"34 条新测试"一致。日志：`target/tmp/wp_i2_{mcp,kernel,asm,lang,asm_lib}.log`。

### 3-2 PRE-EXISTING 回归恢复（REPORT §2/§5-0 的声明）
| 命令 | 结果 |
|---|---|
| `cargo test -j 1 -p aether-lang --test wp_s4_invariants chamfer_volume_change_sign_is_correct` | `1 passed; 0 failed`（exit 0） |
| `cargo test -j 1 -p aether-mcp --test wp_s10_mcp_decompile mcp_decompile_reports_lossy` | `1 passed; 0 failed`（exit 0） |

（注：`wp_s4_invariants` 属于 `aether-lang` 而不是 `aether-kernel`，REPORT 未写 crate 名，首次用 `-p aether-kernel` 会报 "no test target"，不是产品缺陷。）

### 3-3 产品面（**analytic 构建**，非测试代码）
- 构建：`CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app --no-default-features` → exit 0。
- 启动：`target/analytic/debug/aether-app.exe --serve 18923`（`/api/health` = `{"kernel":"AETHER-KERNEL-L6","status":"ok"}`）。
- 脚本化 POST（`target/tmp/wp_i2_probe.py` / `wp_i2_probe2.py`，只走产品 HTTP 入口）：

| 检查 | 实测 |
|---|---|
| PMI 模型 `@param bore_d = 24.0mm ±0.021mm` + `@datum(letter="A")` + `@geometric_tolerance(kind="FLATNESS", zone=0.05mm, datum="A")` → `POST /api/evaluate` | 200 |
| 同上 → `POST /api/export/stp` | 200，**15,909 B**，AP242，`DIMENSIONAL_SIZE_WITH_PATH=1 / GEOMETRIC_TOLERANCE=1 / DATUM_FEATURE=1`；与提交的 `product_pmi_export.stp` **逐字节相同（除 CRLF）** |
| `±0.001` 模型 → `POST /api/mcp` `aether_check_dfm_manufacturability(Cnc3Axis)` | `violation_count=1, tolerance_count=1, tolerance_violations=[DFM-TOL-002]` |
| 无公差模型 → `/api/export/stp` | 200，15,631 B，PMI 出现 **0** 次 |
| 非法公差（400 位 inf / 上<下 / mm 参数带 deg）→ `/api/evaluate` | **422** ×3，reason 分别含 "not finite"、"upper deviation 0.01 is smaller…"、"tolerance unit Degree … does not match" |
| `L=100 ±0.02` 模型 → `aether_export_manufacturing_bundle` | `pmi.entity_count=1`（`dimensional_size:L`）、`drawing.tolerance_dimension_count=1`、`bundle.drawing_dxf` 含 `100 %%p0.02`（我这次 11,874 B，与提交的 11,870 B 因 part_name 不同而差 4 B） |

上述结果与 `product_surface_probe.txt`/`product_dfm_payload.json`/`product_bundle_summary.json` 的声明一致；提交的 `product_pmi_export.stp` 可被我的 analytic 构建**逐字节复现**，说明该产品证据不是手写/过期产物。

### 3-4 STEP 引用完整性（B1 的直接证据）
对提交的 `product_pmi_export.stp` 与我重导出的 `target/tmp/repro_pmi.stp` 做同一检查（Python 统计 DATA 段内 `#id =` 定义与 `#id` 引用）：
```
defs=339, refs=340, undefined refs=[336]
#339 = GEOMETRIC_TOLERANCE('FLATNESS','FLATNESS|datums:A',#336,#13);
#338 = LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(5.0000000E-2),#5);   # 实际量测实体，但无人引用
```
`#336` 在文件中**只有引用、没有定义**；`GEOMETRIC_TOLERANCE` 的 tolerance-zone 量测引用悬空，`LENGTH_MEASURE_WITH_UNIT`（5.0E-2 mm）成为孤儿。内核解析器 `crates/aether-kernel/src/step_parser.rs:287` 的 `parse_length_measure_with_unit(#336)` 返回 `None`，`:238` `.unwrap_or(0.0)` → **GD&T 公差带读回 0.0**；而测试只断言实体计数与 dimensional-size 回读，所以 34 条测试全绿也发现不了。

根因（新代码，`crates/aether-kernel/src/step_io.rs`）：
- `:1400` `let measure = next_id; next_id += 1;` 在**构造 body 时**预留 id；
- `:1417` body 里写 `#{measure}`；
- `:1454` `for body in entities { let id = next_id; next_id += 1; … }` 在**输出时**重新按顺序分配 id。
两者顺序不一致：`DATUM_FEATURE` 构造时不占 id、`LENGTH_MEASURE_WITH_UNIT` 构造时占了 id，输出时前者拿到 `#337`、后者拿到 `#338`，而 `#339` 仍引用预留值 `#336`。只有纯 dimensional-size 的导出（如 bundle 模型）不受影响；**任何带 GD&T 的导出都会产生悬空引用**。同样的预留错误也存在于 `:1394-1399` 的 LENGTH_UNIT fallback 分支。

### 3-5 数字复算
- 3-crate 日志：`grep -c '^test result:'` + 解析 `N passed` → **52 块 / 261 passed / 0 failed**（REPORT ✓）。
- `app_asm` 日志：**30 块（28 个测试二进制 + 2 个 doc-test）/ 214 passed / 0 failed**；REPORT 的 "29 二进制 / 210 passed" ✗。
- 5-crate 519 块：`wp_i2_postmerge.log` 不存在（`git log --all` 为空），无法复算（B2）。

---

## 4. 阻塞项

### B1【必修】`attach_ap242_pmi` 的 id 分配错位：GD&T 实体引用悬空，STEP 实体图不自洽
- 证据：`product_pmi_export.stp:345` 的 `#339 = GEOMETRIC_TOLERANCE(…,#336,…)`，全文件无 `#336` 定义（唯一 undefined ref）；`#338`（LENGTH_MEASURE_WITH_UNIT 0.05 mm）无人引用。我的 analytic 构建重导出与提交产物**逐字节相同**，可稳定复现。根因见 §3-4（`step_io.rs:1400/1417/1454`）。
- 影响：`step_pmi_entities_count` 只做文本计数所以"绿"，但写出的 AP242 对一个不存在的实体取引用，严格 STEP 读者会报错/丢弃 GD&T；REPORT §1.2/§2 的"带真实数值、可读回"对 GD&T 不成立（`step_parser.rs:238` 回读 0.0）。
- 修法（建议）：构造 body 时即分配并携带 id（如 `Vec<(u32,String)>`），或输出时按构造顺序统一重编号；补测试断言 `GEOMETRIC_TOLERANCE` 的 zone 能回读为 0.05，且导出文件**无 undefined `#id` 引用**；Gate-S 用例的 `step_contains` 建议加一条引用完整性 oracle（否则子串断言仍会盖章通过）。

### B2【必修】proven-red 与 "519 passed" 引用的 raw 日志从未入库
- 证据：`proven_red.json:46/:70/:99` 引用 `docs/evidence/waves/WP-I2/proven_red_baseline_{mcp,kernel}_60db96a.log`，但 `git ls-tree b659d03 docs/evidence/waves/WP-I2/` 的 16 个证据文件里没有 `.log`、`git log --all -- 'docs/evidence/waves/WP-I2/*.log'` 为空、磁盘上也搜不到该文件；REPORT`:67` 与 `case_change_record:50` 同样指向它们。REPORT`:54/:86` 的 `wp_i2_postmerge.log`（82 块 / 519 passed）同样未入库，无法复算。
- 说明：红基线本身**结构性成立**（60db96a 上确实无这些能力，见 §2-#4），两条回归的恢复我也已独立复跑为绿；但"日志与叙述一致"这条审查证据链是断的。且 D-036 把"raw 日志齐全"列为合并前提，本包不满足。
- 修法：把两段基线日志与 5-crate 日志提交入库（或重跑基线并留 raw log），或删掉/更正所有指向不存在文件的引用；同时更正 `app_asm` 的 "29/210" 为日志实际的 "28 二进制+2 doc-test / 214 passed"。

### B3【建议】REPORT 的覆盖边界与 `fixed=1/1` 口径需补三处
1. "参与图纸"仅限 MCP bundle（`bundle.drawing_dxf`）；HTTP `/api/export/drawing_dxf` 仍是无公差的 `DimensionSeed::parameter`（`crates/aether-app/src/server.rs:800`）。§1.1/§2 应像 §5-2 一样限定通道，避免读者以为产品图纸都带公差。
2. M09 的 why 点名"公差传播"未交付（§5-4 有披露），但报数未把它计入 `not_covered`；建议在 `not_covered` 里补记或明确"不在 register 计数口径"。
3. 补写 GD&T 的"只存不校验"边界：任意 `kind` 字符串都会写成 `GEOMETRIC_TOLERANCE`；datum 引用只拼进 description 字符串、不校验对应 `@datum` 是否存在；角度公差被模型接受并进检验表，但 DFM 与 STEP dimensional-size 静默跳过（`dfm.rs:138`、`tolerance.rs:355`，无 warning）。

### B4【建议】Gate-S 草案的构建覆盖与断言强度
- 两条 M09 用例都是 `build: analytic`；D-039 要求产品能力类（I/K/D）用例在 default(OCCT) 构建也有真实执行结果。PMI 注入路径两个后端共用，建议把用例改为 `both` 或补 default 构建用例（注意 OCCT-owned 句柄的 STEP 也走同一注入点，值得实测）。
- `step_contains` 子串断言无法区分"实体存在"与"实体图有效"；B1 即为反例。建议加引用完整性/读回数值断言。
- `case_change_record` 的 replacement 缺 `register_ids/title/oracle`（草稿里有）；应用时需以 `gate_s_case_draft.json` 的完整 case 为准。

### B5【建议】小数字/可追溯性瑕疵
- REPORT`:71` "改动产品文件 8 个"，但 diff 实际是 10 个产品源文件（`lang/{tolerance(新),ast,parser,lib}`、`assembly/{tolerance(新),dfm,lib}`、`kernel/{hlr_drafting,step_io}`、`mcp/tools`）。
- `proven_red.json:18,21-23` 的 `baseline_note`/`merge_commits` 只记到 `2ac9913`/master `aaf2bcf`，与最终 `2a16617`/master `26bde6c` 不一致（stale）。
- `product_surface_probe.txt` 未记录所测 HEAD/二进制 sha（GATE_S_SPEC §4.4 的可追溯要求）；`fmt_check.txt` 为空文件（无 exit code 记录）。
- 证据里的 `.stp/.dxf` 未固定 EOL：git blob（15,909/11,870 B）与 Windows 检出（16,257/14,028 B）不同；建议 `.gitattributes` 对 `docs/evidence/**` 的二进制/产物类文件标 `-text`，避免后续核对者拿工作区文件对不上报告字节数。

---

## 5. 第一轮结论（有条件可信，已被第二轮复审取代）

**有条件可信。** 两条计划判据（`tolerance_participates_in_dfm`、`step_pmi_entities_count`）在 analytic 构建上真实变绿、公差确实改变了 DFM 判定并且 STEP 里确有可数 PMI 实体；但新写的 `attach_ap242_pmi` 在带 GD&T 的导出中产生悬空引用（GD&T 公差带回读为 0、STEP 实体图不自洽，B1），且 proven-red/519 passed 所引 raw 日志从未入库（B2）——按 D-036 需在 master 上小修 B1/B2 后由本审查代理复审。

---

## 6. 复审（第二轮，修复后）

- 复审对象：修复分支 `task/WP-I2` tip **`8ec0472`**（B1 修复 `c9776dc`；B2/B3/B4/B5 修复 `c6e586a`；补日志 `8c2c235`、`c883342`），合并提交 **`1550024`**（master @ `d17dfff` + 分支 tip）。
- 复审环境：`G:\newcad\.worktrees\lead-master`（复审开始 master @ `1550024`；复审期间 master 前进到 `bda7e45`/`9844e95`，为 WP-K8 证据合并，`git diff --stat 1550024 <HEAD> -- <WP-I2 产品/测试/证据文件>` 为空）；`CARGO_TARGET_DIR=G:/newcad/target/WP-I2`；其余同 §1。
- 复审日期：2026-12-07 20:15–20:45（+08:00）。只针对 §4 的 B1–B5 复核；§1–§3 已成立的部分不重复论证，但判据测试与新增 B1 测试在合并树上全部重跑。

### 6.1 B1【必修】已修复：PMI 实体 id 一次分配、实体图闭合、GD&T 可回读

- 代码：`crates/aether-kernel/src/step_io.rs` 新增 `push_pmi_entity()`——id 在 body 构造时分配并与 body 一起存入 `Vec<(u32, String)>`，输出循环按存储 id 逐字写出，不再"构造时预留、输出时重编号"；`LENGTH_UNIT` fallback 也走同一函数。另新增 `check_step_entity_graph()`（DATA 段定义/引用集合，报告 `undefined_references`）。
- 修复后产物（`1550024` 的 `product_pmi_export.stp`，工作区 **15,909 B**，独立 Python 复核）：`defs=339 / undefined refs=[]`；`#336 DATUM_FEATURE('A',#13,.T.)`、`#337 LENGTH_MEASURE_WITH_UNIT(5.0E-2,#5)`、`#338 GEOMETRIC_TOLERANCE(...,#337,#13)`、`#339 DIMENSIONAL_SIZE_WITH_PATH(...)`——GT 的 zone 引用解析到真实 measure（修复前是悬空 `#336`、measure 实体孤儿）。
- 新增测试：kernel `wp_i2_tolerance_pmi` +3（共 8 条）——`pmi_entity_graph_is_closed_and_typed`、`geometric_tolerance_zone_roundtrips`（zone 回读 0.05）、`committed_product_pmi_export_is_closed_and_readable`（直接校验提交产物）；MCP `step_pmi_entities_count` 增加实体图闭合 + zone 回读断言。
- 产品证据：`product_surface_probe.txt` 增加 `repo_head=167f7b1…`、`binary_sha256=63685f…`、`entity_graph={"definitions":339,"references":333,"undefined_references":[]}`、`entity_graph_closed=True`。

### 6.2 B2【必修】已修复：raw 日志入库且与叙述一致

- `git ls-tree 1550024 docs/evidence/waves/WP-I2/` 现含且跟踪：`proven_red_baseline_mcp_60db96a.log`（151 行）、`proven_red_baseline_kernel_60db96a.log`（59 行）、`wp_i2_postmerge.log`（1148 行），另含两条历史 master 红日志 `master_pre_existing_red_wp_s4_chamfer.log` / `…_wp_s10_decompile.log`。
- 基线日志表头含 baseline worktree / commit `60db96ad…` / 探针文件 / 命令 / `exit code: 101`，尾部为 `test result: FAILED. 0 passed; 2 failed`（mcp）与 `0 passed; 1 failed`（kernel）——与 REPORT §3 一致。
- `wp_i2_postmerge.log` 表头含 HEAD `8c2c235`、5-crate 命令、`exit code: 0`、`89 blocks / 599 passed / 0 failed`；我按日志逐块复算 = **89 blocks / 599 passed / 0 failed**，日志内含 3 条 B1 新测试与两条历史回归 `ok`。其 HEAD `8c2c235` 与最终合并树的 WP-I2 代码一致（`git diff --stat 8c2c235 1550024 -- crates/aether-kernel/src/step_io.rs` 等为空；两棵树差异来自其他 WP 的合并）。
- 另：`acceptance_required_3crate_final.txt` 复算 = **56 blocks / 317 passed / 0 failed**（与 REPORT §2 一致）；`acceptance_wp_i2_named_tests.txt` 表头含 HEAD `c6e586a`，输出 `entity graph … undefined_references: []` 与 `GD&T zone read back = 0.05 mm`。

### 6.3 B3【建议】已落实

- REPORT §1.1 图纸行改为"通道限定"：只有 MCP `bundle.drawing_dxf` 带公差，HTTP `/api/export/drawing_dxf` 不带（§5-2 披露保留）。
- `not_covered` 1 → **2**：新增 M09 的"公差传播"（布尔/特征链/全局容差 R24 / WP-K9 域）未交付。
- 新增 §5-6（GD&T `kind` 不做白名单校验、datum 引用只拼 description 不校验）与 §5-7（角度公差被 DFM / STEP dimensional-size 静默跳过、无 warning）。

### 6.4 B4【建议】已落实

- `gate_s_case_draft.json` 两条用例 `build: analytic → both`（D-039：default 构建也执行）；修改的 `C-AUDIT-M09-pmi-fast` 增加 `step_entity_graph_closed` 期望；`case_change_record` 新增 `proposed_assertion_types` 并给出实现提示——`tools/gate_s` 仍未改，该断言类型是**提案**（record 明确写"needs gate instrumentation"），不是"已实现"。
- 记录与草稿逐字段一致（old/new steps+expect、新 case spec、build_change）；`approved_by` 仍为 pending（诚实）。

### 6.5 B5【建议】已落实

- REPORT 数字订正：产品文件 8→**10**；新测试 34→**37**；app_asm 29/210→**30 块（28 二进制+2 doc-test）/ 214 passed**；5-crate 82/519→**89/599**；补 3-crate **56/317**；`proven_red.json` 的 merge_commits/baseline_note 更新。
- `fmt_check.txt` 现含 HEAD/命令/`exit code: 0`；`clippy.txt` 含 HEAD/命令/exit 0；`product_surface_probe.txt` 含 repo_head + binary sha256；新增 `.gitattributes`（`*.stp -text`、`*.dxf -text`）使产物字节可精确复核。

### 6.6 复跑（合并树 `1550024`，lead-master worktree）

| 命令 | 结果 |
|---|---|
| `cargo test -j 1 -p aether-mcp --test wp_i2_tolerance_pmi` | `6 passed; 0 failed`（exit 0） |
| `cargo test -j 1 -p aether-kernel --test wp_i2_tolerance_pmi` | `8 passed; 0 failed`（exit 0；含 3 条 B1 新测试） |
| `cargo test -j 1 -p aether-lang --lib tolerance::tests` | `13 passed; 0 failed`（exit 0） |
| `cargo test -j 1 -p aether-assembly --test wp_i2_tolerance` | `4 passed; 0 failed`（exit 0） |
| `cargo test -j 1 -p aether-assembly --lib tolerance::tests` | `6 passed; 0 failed`（exit 0） |

合计 **37/37**，与 REPORT 订正后的"37 条新测试"一致（复跑在 `1550024` 树上；之后 master 的 WP-K8 证据合并未触及 WP-I2 文件，结论不变）。注：完整 3-crate / 5-crate 套件本次未在合并树上重跑（并发构建争用，`Blocking waiting for file lock` 超时被中断）；其 raw 日志已入库且计数经按日志复算一致（56/317、89/599），判据测试本身已在合并树上独立复跑为绿。

### 6.7 残余观察（不阻塞）

1. `acceptance_required_3crate_final.txt` 无 provenance 表头（named/postmerge 日志有）；建议下次补 HEAD/命令/exit code。
2. `tools/gate_s` 尚未实现 `step_entity_graph_closed`：应用该用例前需 gate owner 落地，否则该期望键会被 model.py 忽略（record 已写明"proposal"）。
3. `.gitignore` 已有 `!docs/evidence/**/*.log` 反例且日志已跟踪，REPORT 中"因 `.gitignore` 忽略 `*.log` 用 `git add -f`"的说明已过时（仅解释性文字）。
4. `product_drawing.dxf` 在 lead-master 工作区仍为 14,028 B（该文件本轮未改动、检出早于 `.gitattributes`；blob/报告字节 11,870 B 正确；fresh checkout 会按 `-text` 得到 11,870 B）。

---

## 7. 复审结论

**可信（阻塞项 0）。** B1 的悬空引用缺陷已由 `c9776dc` 真正修掉（id 一次分配 + 实体图闭合 + GD&T zone 回读 0.05；合并树独立复跑 37/37 绿、提交产物 15,909 B 无 undefined ref）；B2 的 raw 日志已入库且计数与叙述一致；B3–B5 的报告/用例/数字订正均已落实。第一轮"有条件可信"的条件已满足，按 D-036 可记为已审。
