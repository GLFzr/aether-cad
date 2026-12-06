# WP-I6 独立审查报告（REVIEW）

**对象**：`task/WP-I6` @ `916d7ed`（代码 tip `ba8157c`，两者代码 diff 为空）；声称基线 `master` @ `92d26d4`。
**审查人**：rev-i6（无项目历史记忆，未参与实现）。
**日期**：2026-12-06。
**审查方式**：读代码 + 独立复跑判据 + 4 组破坏性注入（全部恢复）+ 手算 7 件体积。未改任何产品代码/测试，未提交；本文件是本轮唯一写入。

---

## 1. 判定

**有条件可信（Conditionally trustworthy）**。

**可信的部分（已实测，不是听报告）**

1. **63 件是参数化生成，不是 63 个写死模型。** 库本体是 `crates/aether-standards/data/standards.json` 的尺寸表（10 个族、63 行：15/5/8/8/6/4/4/6/3/4）；每族一个生成器（`src/generators.rs:90-120` 分派到 `generators.rs:157/201/230/260/290/319/323/327/361/394/422` 十个函数）；`StandardPart::recipe()` 每次调用按尺寸行重新生成 Op 列表（`src/catalog.rs:180-182`），件号由前缀+designation 拼出（`src/catalog.rs:285-307`）。`src/` 内无逐件写死模型（grep 到的 `M8x30` 只在注释/错误文案里）。
2. **"体积对手算闭式 63/63 最差 4.012e-15" 可信。** 我复跑得到同一行输出（63 parts, worst 4.012e-15 (CHS48.3x3.2)）；并独立手算了 7 件（螺钉/型材/轴承/板/螺母/垫圈/圆管），全部与内核体积一致（见 §2.3）。内核体积是精确 B-Rep 的解析体积（`crates/aether-kernel/src/exact_tessellator.rs:1980-1987`：闭合精确 B-Rep 时用 `exact_signed_vol`，不是网格散度积分），所以 1e-15 级一致是真实的。
3. **型材不是"方角包络冒充 RHS"、轴承不是包围盒冒充。** 型材确实是**方角**矩形管（`generators.rs:290-317`：外矩形−内矩形），报告和 crate 文档都明写"square-cornered envelope / 外圆角与壁厚公差未建模"；轴承确实是一个环（`generators.rs:361-386`：外圆柱−内圆柱），明写"envelope, races/balls 不建模"。两者都是如实披露的**简化**，不是把包围盒说成精确件。手算：RHS40x40x3 方角模型 44400 mm³（真实 EN 10219 圆角截面约 41310 mm³，方角包络偏大约 7.5%，属已披露的简化）；BEARING-6001 环体 4021.239 mm³。
4. **`part()` 引用后体积 == 直接生成（≤1e-9）是真断言。** `tests/wp_i6_catalog.rs:114-153` 把每件的 `aether_module_source()` 解析、经 WP-D2 `build_assembly` 建成实例，再断言 `instance.volume_mm3` 与内核直建体积相对误差 ≤1e-9（`wp_i6_catalog.rs:145-152`）。破坏性注入 ④（把 DSL 数字格式化改成 6 位小数）立刻把它打红（120.78709309 vs 120.78709469，1.3e-8 > 1e-9），证明该断言在验真东西。
5. **5 件装配的 BOM/质量/每件一 solid 是真数据。** `tests/wp_i6_assembly.rs:141-303`：5 个库件（CHS42.4x3.2 / ISO4032-M8 / CP80x80x8 / ISO7089-M8 / ISO4762-M8x30）→ 5 行 BOM（数量 1、单件体积、单件质量、行质量=单件×数量、总质量=行和）；质量 = 内核体积 × 材料密度（`crates/aether-assembly/src/assembly.rs:61-71` 材料表，钢/结构钢均 7850 kg/m³），总质量 0.715963 kg 与手算 ΣV×7.85e-6 一致；6 条 mate（offset×3/parallel×2/coincident×1）由 `mates.rs:347-365` 按声明位姿**实测残差**后判 satisfied（默认容差 1e-3 mm）；STEP 的 5 bodies/5 shells 是从导出的 Part 21 文本里数 `MANIFOLD_SOLID_BREP(`/`CLOSED_SHELL(` 得到的真实计数（`assembly.rs:253-254`）。破坏性注入 ②a（把 PLATE 下移 0.7 mm）打红 mate 残差 0.7 mm > 0.001 mm；注入 ②b（保持 6 条 mate 全 satisfied、但让 TUBE 与 PLATE 重叠 0.5 mm）打红 `body_count 4 != 5`——两条断言都不是空断言。
6. **无越界改动。** `git diff --name-status 92d26d4 HEAD` 只含：新 crate `crates/aether-standards/**`、根 `Cargo.toml` +1 行 member、`Cargo.lock` +12 行（仅新 workspace 包，无新外部依赖）、`docs/evidence/waves/WP-I6/**`。`crates/aether-assembly`、`aether-lang`、`aether-kernel`、`aether-contracts`、`apps/`、`tools/gate_s/` 的 diff 全为空；`docs/` 下除本 WP 证据目录外 0 改动（`CAPABILITY_SCOPE.md` S7 仍为"未解禁"，未提前改口径，符合 WP-X2 才改措辞的约定）。
7. **没有放宽/删除/跳过既有断言**：全部测试文件都是新增；新 crate 内无 `#[ignore]`/`should_panic`/`assert!(true)`。fmt 我复跑 `cargo fmt -p aether-standards -- --check` = exit 0。
8. **Gate-S 草案 pending 是诚实的**：`gate_s_case_draft.json` 4 条全部 `instrumentation_status = pending_gate_owner_standards_op`，并明写"插桩前不得计入任何 PASS/REFUSED 比例"（`REPORT.md:110-113`、`case_change_record.json:74`）；未伪造 Gate-S 结论。
9. **proven-red 形式合法但只是"缺失级"红**：基线 master 无该 crate（`git show master:crates/aether-standards` 失败、`cargo test -p aether-standards` exit 101）；test-only commit `4dfcaa3` 的 `src/lib.rs` 只有 1 行占位、两条测试 import 不存在的符号 → 编译红（E0432）必然成立。对"新建能力"类 WP 这是可接受的 red，但它证明的是"能力不存在"，不是"旧行为错"。

**必须修的一条诚实性缺陷（合并前）**

- **M25 的 register 记账 overclaim + 把 M25 原文读反。** `register.json:970` 的 M25 原文是：`标准件/型材库不足（无 RHS 型材；轴承仅包络；无焊缝/结构分析）`——这是**三项不足的列举**。本 WP 实际交付的是"有 RHS/SHS/CHS 型材 + 新增紧固件/连接件库"，但**轴承仍只有包络**（正是 M25 列为不足的那一项），**焊缝/结构分析完全没做**。报告却写 `fixed = 1（M25）/ resolved = 1（M25）/ not_covered = 0`（`REPORT.md:4`），并在 4 处把"M25 原文"说成要求包络：`REPORT.md:116`、`generators.rs:359-360`、`lib.rs:49`、`case_change_record.json:14`。按 WP-D2 的先例（`WP-D2/REPORT.md`：fixed=1/resolved=1/not_covered=1，并逐条映射 M01/M02 残余），M25 至少应记 partial/not_covered（轴承真几何、焊缝/结构分析），而不是 resolved=1/not_covered=0；"M25 asks for a bearing envelope"必须改成"M25 把'轴承仅包络'列为不足，本 WP 保留该包络、不解决该子项"。这是"把未解决项写成已解决"的记账错误，属 V3 §0 诚实硬约束，修法只是文档/注释，不动代码。
- 附带：`case_change_record.json:14` 对 M25 的引文是坏的（"无轴承世界, 无焊接/结构件库"），与 `register.json:970` 原文不符，必须照抄原文。

**低危数据/文档不准确（建议合并前顺手修）**

- 螺母孔 `d * 0.425` 被注释/文档写成"nominal minor diameter"（`generators.rs:234`、`standards.json:3`、`REPORT.md:114`、`tests/wp_i6_catalog.rs:306`）。0.425d = 0.85d 是**攻丝底孔**（M8→6.8 mm），ISO 4032 M8 的公称小径 D1≈6.647 mm（0.831d）。作为包络建模用 6.8 可以，但不能叫"公称小径"。
- 角码的 `standard` 字段写 `"DIN 7976 style angle bracket"`（`standards.json:501`）。DIN 7976 是**六角头自攻螺钉**标准，不是角码；要么改成非标（如"AETHER angle bracket series"，与 cleat plate 的处理一致），要么给正确来源。
- "M8x30 螺钉若用包围盒会偏 ~107%"（`REPORT.md:24`、`tests/wp_i6_catalog.rs:286-287`）用的是 13×13×30；该件真实包围盒是 13×13×38（头 8 + 杆 30），偏 **+162.6%**。结论方向不变，数字不准确。

**结论**：能力本身真实、测试真实、破坏性验证成立，不存在"假 B-Rep / 假装配 / 假 STEP"；但 M25 记账与归因不诚实（文档级），需在合并前修正。**阻塞项 1 条（文档/记账，非能力）**。

---

## 2. 判据复跑

环境：`cd /g/newcad/.worktrees/WP-I6`；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I6`；`cargo -j 1`；输出先重定向文件再读。

### 2.1 判据表

| # | 判据（来源） | 声称 | 我复跑的命令与实测 | 结论 |
|---|---|---|---|---|
| 1 | `standard_parts_catalog_50`（V3 §4.5 WP-I6 完成判据） | 63 件 ≥50，逐件可生成/体积>0/可导出/可 `part()` 引用 | `cargo test -j 1 -p aether-standards --test wp_i6_catalog` → **exit 0，3 passed**；`--nocapture` 打印 `63 parts (fastener=36 profile=14 bearing=6 connector=7)`，63 行体积 | **PASS** |
| 2 | 真几何：体积对手算闭式（`standard_part_volumes_match_closed_form`） | 63/63，最差 4.012e-15（限 1e-9） | 同上 → `WP-I6 closed-form volume check: 63 parts, worst deviation 4.012e-15 (CHS48.3x3.2), tolerance 1.0e-9` | **PASS** |
| 3 | `standard_part_assembly_end_to_end`（WP 自定） | 5 件、5 行 BOM、6 mate 全 satisfied、STEP 5 bodies/5 shells、总质量 0.715963 kg | `cargo test -j 1 -p aether-standards --test wp_i6_assembly -- --nocapture` → **exit 0，2 passed**；打印 `5 parts, 5 BOM lines, 6 mates (0 unsatisfied), total mass 0.715963 kg, STEP 5 bodies / 5 shells` | **PASS** |
| 4 | 整库一次性装配（`standard_parts_all_assemblable_in_one_assembly`） | 63/63 进同一装配模块，63 行 BOM，总质量 14.945905 kg | 同上 catalog 套件 → 打印 `63 library parts assembled in one module, 63 BOM lines, total mass 14.945905 kg` | **PASS** |
| 5 | `cargo test -j 1 -p aether-standards` 全绿 | 10 passed（4 单元 + 5 集成 + 1 doctest） | **exit 0**：lib 4 passed / wp_i6_assembly 2 / wp_i6_catalog 3 / doctest 1 = **10 passed / 0 failed / 0 ignored** | **PASS** |
| 6 | `cargo test -j 1 -p aether-assembly` 全绿、既有测试一个不少 | 66 passed（42 + 13 + 11） | **exit 0**：42 + 13 + 11 + 0 = **66 passed / 0 failed / 0 ignored** | **PASS** |
| 7 | 两个验收用例（复跑两条判据） | 分别 ok | 用例 1/3 各跑 2 次（全套件 + 过滤单跑），两次均绿，数字与证据日志逐字一致 | **PASS** |
| 8 | fmt | `cargo fmt -p aether-standards -- --check` exit 0 | 我复跑 → **exit 0**（输出为空；与 `fmt_check.log` 0 行一致） | **PASS** |
| 9 | proven-red | master 无 crate（exit 101）；`4dfcaa3` 上编译红（E0432） | 基线命令可复现（master 无该路径/包）；`git show 4dfcaa3:crates/aether-standards/src/lib.rs` = 1 行占位，测试 import 的 `Catalog/Category/StandardPart/assembly_module_source/...` 均不存在 → 编译红必然成立。**未在 4dfcaa3 上重跑**（见 §5） | **PASS（间接）** |
| 10 | 证据日志与实测一致 | `criteria_*_green.log`、`test_suite_*.log` | 63 件逐件体积、worst 4.012e-15、5 parts/6 mates/5 bodies、10/66 均与我的复跑输出一致 | **PASS** |

### 2.2 "63 件是参数化还是写死"的直接证据

| 项 | 位置 | 结论 |
|---|---|---|
| 尺寸表 | `crates/aether-standards/data/standards.json`（575 行，10 family，63 size 行） | 库=数据 |
| 族→生成器分派 | `src/generators.rs:90-120` | 10 个族 10 个生成器 |
| 生成器实现 | `generators.rs:157`(螺钉) `:201`(六角螺栓) `:230`(螺母) `:260`(垫圈) `:290/319/323`(RHS/SHS/CHS) `:361`(轴承) `:394`(角码) `:422`(连接板) | 每族一段参数化 Op 序列 |
| 每次按行重算 | `catalog.rs:180-182`（`recipe()` 每次由 dimensions 重建） | 无缓存写死模型 |
| 件号生成 | `catalog.rs:285-307`（prefix+designation） | 63 个 id 由表生成 |
| 反写死断言 | `tests/wp_i6_catalog.rs:236-260`（同族多规格体积必须不同） | 防"一个模型复制 63 份" |

### 2.3 我自己的手算（独立于测试里的 closed_form 函数）

| 件 | 手算公式 | 手算值 (mm³) | 内核/报告值 | 相对差 |
|---|---|---|---|---|
| ISO4762-M8x30 | π(13/2)²·8 − (√3/2·6²)·4 + π(8/2)²·30 | 2445.115132491 | 2445.115 | ~2e-10（打印舍入） |
| RHS40x40x3 (L=100) | (40·40 − 34·34)·100 | 44400.000000 | 44400.000 | 0 |
| BEARING-6001 | π/4(28² − 12²)·8 | 4021.238596595 | 4021.239 | ~1e-10 |
| CP80x80x8 | 80²·8 − π/4·11²·8 − 4·π/4·9²·8 | 48403.982538305 | 48403.983 | ~4e-10 |
| ISO4032-M8 | (√3/2·13²)·6.5 − π(0.425·8)²·6.5 | 715.269634066 | 715.270 | ~5e-10 |
| ISO7089-M8 | π/4(16² − 8.4²)·1.6 | 233.030776673 | 233.031 | ~1e-10 |
| CHS48.3x3.2 (L=120) | π/4(48.3² − 41.9²)·120 | 54407.358211929 | 54407.358 | ~4e-9（3 位打印） |

结论：63 件体积数字是**该几何的真实解析体积**，不是包围盒/估值。M8x30 的真实包围盒是 13×13×38 = 6422 mm³（比件大 162.6%），任何 bbox 冒充都会被 1e-9 闭式断言打红（破坏性验证 ① 已实证）。

---

## 3. 破坏性验证记录

所有注入均为临时改文件、跑测试、从备份原样恢复；最终 `git status --porcelain` 为空、两套件复跑全绿（§2 表 5/6）。

| # | 注入内容 | 位置 | 期望 | 实测（exit / 断言） | 恢复 |
|---|---|---|---|---|---|
| ① | 把 RHS/SHS 族生成器改成**实心矩形盒**（去掉内腔，即"包围盒冒充型材"） | `src/generators.rs` `hollow_rect_section` 的 Op 列表 | 体积闭式断言红 | **exit 101**：`standard_part_volumes_match_closed_form` panic `RHS40x40x3: modelled volume 160000 mm³ deviates from the closed form 44400 mm³ by 2.6036e0 (limit 1e-9)`。**注意**：同一注入下 `standard_parts_catalog_50` 仍然 **ok**（它只查体积>0/可导出/可引用，不查体积对不对）→ 真几何的守卫是闭式用例，不是 catalog_50 本身 | 已恢复，绿 |
| ②a | 装配布局重叠：PLATE 从 z=100.2 下移到 99.5（压入 TUBE 0.5 mm） | `tests/wp_i6_assembly.rs` `bolted_cleat_joint()` | mate 或每件一 solid 红 | **exit 101**：`mate #0 (offset between 'TUBE' and 'PLATE') must be satisfied ... residual 0.7 mm > tol 0.001 mm` → mate 是真实测量 | 已恢复，绿 |
| ②b | 保持 6 条 mate 全部 satisfied、但让 TUBE/PLATE 几何重叠：PLATE=99.5、WASHER=107.6、BOLT=109.3、TUBE-PLATE 距离改 −0.5 | 同上 | "每件一 solid"红 | **exit 101**：`one MANIFOLD_SOLID_BREP per standard part: 5 parts must export 5 bodies, the writer produced 4`（TUBE+PLATE 并成一个连通体）→ body_count 是真实几何计数，不是假设 N==N | 已恢复，绿 |
| ③a | 删 1 件（去掉 RHS120x60x5，63→62） | `data/standards.json` | 任务书期望 `catalog_50` 红 | **exit 0：3 passed，全绿**。`catalog_50` 只断言 `catalog.len() >= 50`（`wp_i6_catalog.rs:163`），62 仍 ≥50；闭式用例与整库装配用例同样绿 → **单件删除在当前 Rust 见证下不可见**（不是造假，是阈值判据的固有边界；Gate-S 草案的 `family_size_counts_min` 若插桩才能钉住 63） | 已恢复，绿 |
| ③b | 删 14 件（iso4762 只留 1 个规格，63→49） | 同上 | `catalog_50` 红 | **exit 101**：`standard_parts_catalog_50` panic `M25 asks for at least 50 assemblable standard parts, the catalog has 49` | 已恢复，绿 |
| ④ | 把 DSL 数字格式化从最短往返改成 6 位小数（制造 part() 通道精度损失） | `src/recipe.rs` `num()` | `part()` 引用体积断言红 | **exit 101**：`ISO4762-M3x8: the volume read through part(...) (120.78709309293477) must equal the directly built volume (120.78709468718627)`（1.3e-8 > 1e-9）→ 该断言在验真东西 | 已恢复，绿 |

恢复后最终复跑：`cargo test -j 1 -p aether-standards` exit 0（10 passed）、`cargo test -j 1 -p aether-assembly` exit 0（66 passed）、`git status --porcelain` 空。

---

## 4. 问题清单（按严重度）

### P1 — 合并前必须修（诚实性，文档级，不动代码逻辑）

1. **M25 记账 overclaim**：`REPORT.md:4` 写 `fixed = 1 / resolved = 1 / not_covered = 0`；但 `register.json:970` 的 M25 = `标准件/型材库不足（无 RHS 型材；轴承仅包络；无焊缝/结构分析）`。本 WP 解决了"无 RHS 型材"并新增紧固件/连接件，但**轴承仍是包络**（M25 明列不足项）、**焊缝/结构分析未做**。应按 WP-D2 先例记 partial（如 fixed=1、resolved=0 或 not_covered 记 M25 残余子项），并像 WP-D2 那样逐条映射。`case_change_record.json:7-14` 同错。
2. **把 M25 原文读反（4 处）**：`REPORT.md:116`（"轴承为包络（M25 原文要求 envelope）"）、`src/generators.rs:359-360`、`src/lib.rs:49`、`docs/evidence/waves/WP-I6/case_change_record.json:14`（"out of M25's 'envelope' ask"）。M25 是把"轴承仅包络"当**不足**列举，不是要求包络；应改为"M25 把'轴承仅包络'列为不足，本 WP 保留包络、该子项未覆盖"。
3. **M25 引文损坏**：`case_change_record.json:14` 引成"无轴承世界, 无焊接/结构件库"，与 `register.json:970` 原文不符，照抄原文即可。

### P2 — 建议合并前顺手修（数据/文档准确性）

4. **螺母孔被称"公称小径"，实为攻丝底孔**：`generators.rs:234`（`d*0.425; // nominal minor diameter`）、`data/standards.json:3`、`REPORT.md:114`、`tests/wp_i6_catalog.rs:306-309`。0.425d=0.85d 是攻丝底孔（M8=6.8），ISO 4032 M8 公称小径 D1≈6.647（0.831d）。建模用 6.8 可以，改称"攻丝底孔/装配包络孔"即可。
5. **角码标准号错误**：`data/standards.json:501` `"DIN 7976 style angle bracket"`。DIN 7976 是六角头自攻螺钉，不是角码；建议改成非标系列名（与 cleat plate 的 "AETHER cleat plate series" 一致）。
6. **bbox 偏差数字不准**：`REPORT.md:24`、`tests/wp_i6_catalog.rs:286-287` 的 "~107%" 用 13×13×30；真实包围盒 13×13×38 = 6422 mm³，偏 +162.6%。不影响结论（仍远大于 1e-9）。

### P3 — 低危/说明

7. `tests/wp_i6_catalog.rs:84-91` 的 `representation_honesty` 分支是**死分支**：`HybridGeometryKernel` 只对 fillet 存 honesty（`crates/aether-kernel/src/tessellator.rs:368-370, 750`），extrude/cylinder/boolean 均返回 None，63 件都走不到该断言。"非降级精确 B-Rep"实际由 `write_step_with_honesty` 的非降级检查兜住（该检查是真的：无 exact B-Rep 会写 FACETED_BREP 并 `degraded:true`，`step_io.rs:688-706`）。建议删掉死分支或改注释，避免"看起来查了"。
8. **`catalog_50` 是阈值判据**（`wp_i6_catalog.rs:163`）：63→62 不会红（破坏性 ③a 实证），"63 件"这个精确数只存在于日志和 Gate-S 草案的 `family_size_counts_min`；若 Lead 要求钉住 63，需加 `assert_eq!(catalog.len(), 63)` 或插桩草案。
9. **装配件名"bolted cleat joint"略夸大**：`tests/wp_i6_assembly.rs:44-51` 中 NUT 在 z=72，而 BOLT 杆 z∈[80,110]——螺母与螺杆**不啮合**（差 1.5 mm），螺母悬在管腔里。报告 `REPORT.md:115` 已如实写"螺母与螺钉是同轴分离放置（无 DOF 求解器）"，但"螺栓压板节点"的措辞会让读者以为是可工作的连接。判据只要求"≥3 标准件 + mate satisfied"，不影响通过；建议措辞降级为"同轴布置的装配演示"。
10. `docs/evidence/waves/WP-I6/workspace_check.log` 只有 3 行（无命令、无 exit code）；`fmt_check.log` 为 0 字节（成功时 fmt 无输出，合理，我复跑 exit 0）。证据强度偏弱，但不影响结论。
11. `case_change_record.json` 放在 `waves/WP-I6/` 而非 `docs/evidence/gate_s/case_change_records/`——与 WP-D2 先例相同（WP-D2 审查也记为 P3），受写范围限制，可理解。

### P4 — 记录性说明（非缺陷）

12. proven-red 是"能力缺失级"（crate 不存在 / 占位 lib 编译红），不是"旧行为错误"级。对新建能力 WP 合法，但证明力限于"不存在→存在"。
13. 库目前**没有产品面**（无 HTTP/MCP/DSL 关键字；`aether-app`/`aether-mcp` 未依赖它），"可装配"由测试里的 `part(...)` + `build_assembly` 证明。报告 §5.1 如实写了 Gate-S 无法驱动、需 gate owner 加 `standards` op。V3 WP-I6 scope 是"新 crate"，不越界；但若对外宣称"标准件库可用"，需先接产品面。
14. `register.json` 未更新（M25 仍 open）——与 WP-D2 合并后 M01/M02 仍 open 的先例一致，属 Lead/WP-X2 职责，不算 WP 问题。

---

## 5. 未验证处（明确写"未验证"，不猜）

1. **未在 `4dfcaa3` 上重跑 proven-red**：该 commit 的 crate 是 1 行占位 + import 缺失符号，编译红由代码内容可必然推出；但未另建 worktree/target 实跑（避免额外构建与并发）。
2. **未跑 `cargo check --workspace` / clippy / 全 workspace 测试**：按 WP 指定只跑了 `-p aether-standards` 与 `-p aether-assembly`；其他 crate 的 0 改动由 `git diff` 证明，新增 crate 是纯增量，理论上不影响它们，但未实测全 workspace。
3. **未验证合并到当前 master 后的绿**：审查期间 master 从 `92d26d4` 前进到 `0c4c9f2`（WP-K5 合并，改 kernel/app/mcp/契约）。`git merge-tree --write-tree master HEAD` → exit 0、无 CONFLICT（文本可干净合并），但**合并后测试未跑**；分支基线仍是 `92d26d4`，Lead 合并后需重跑 §2 表 5/6。
4. **未在 OCCT 后端（`--features occt`）下验证**：WP-I6 是纯解析内核 crate，测试用 `HybridGeometryKernel`；没有 occt 路径可验（也不应要求）。
5. **未做 STEP 重导入/外部 CAD 消费验证**：只验证 STEP 文本含 `MANIFOLD_SOLID_BREP`/`CLOSED_SHELL` 且非降级，未用 WP-D5 的导入器把 63 件读回来比体积/拓扑（WP-I6 判据不含 roundtrip）。
6. **未逐件核对 63 件的标准尺寸是否符合 ISO/EN 原文**：抽查了 ISO 4762/4017/4032/7089 主要规格与 EN 10219 常见 CHS 外径，数值与常见表值一致；但未做全量标准原文核对，也未核 EN 10219 的 RHS/SHS 系列长度/壁厚是否为该标准的合法组合（表里的 L=100/120/150/200/250 是切长，非标准值）。
7. **未验证 `Gate-S` 草案 JSON 是否被 `tools/gate_s` 的 schema 接受**：草案在 `tools/gate_s/**` 之外、状态 pending，未接入 runner；`instrumentation_status` 字段不是现有 runner 的字段（WP-D2 先例同）。
8. **未验证 63 件"可被外部 part() 引用"的语法面**：当前 `part(...)` 引用的是库**生成到模型文本里的几何**（`emit_dsl`），不是 `part("BOLT", standard="ISO4762-M8x30")` 这种库引用语法。报告措辞"可被普通 part(...) 引用"在"生成的 let 可被 part() 引用"意义上为真；若 Lead 期望的是"用户写库件号即引用"，则当前不成立（属产品面缺口，非本 WP 判据）。

---

## 6. 附：审查期间环境事实

- 审查时分支 tip `916d7ed`；代码 tip `ba8157c`；`git diff ba8157c HEAD -- crates/ Cargo.toml Cargo.lock` 为空（证据 commit 未夹带代码）。
- 审查期间 master 由 `92d26d4` 前进到 `0c4c9f2`（WP-K5）；分支 merge-base 仍 `92d26d4`。
- 同机另有一个 `cargo test -j 1 --workspace`（WP-K5 的构建）在跑；我的复跑用私有 `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I6`、`-j 1`，未干扰。
- 我未修改任何产品代码/测试；4 组破坏性注入均从 `G:/newcad/target/tmp/review-i6/backup/` 原样恢复，最终 `git status --porcelain` 为空。
