# WP-S7 独立审查报告（S02/S15 空件/零间隙/退化拒绝）

- 审查对象：`task/WP-S7`，审计时 HEAD `c4380b1`（修复 `56fbb9b` + 证据提交；两提交差异仅 `docs/evidence/waves/WP-S7/**`）
- 审计时 master：`78b17e3`（任务书写入时）→ 审查期间被 Lead 连续推进到 `42a3eed` → `8fffb25` → 审计结束时 `1db3c0a`（合并 WP-S2/S6/WP0.3 等）
- 环境：Windows / MSYS2，cargo 1.99.0，`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S7`，`-j 1`；默认构建（纯 Rust `HybridGeometryKernel`）；occt 构建用环境给定 `OCCT_ROOT`
- 审查方式：读代码定根因 + 复跑判据 + 独立破坏性回滚（未改代码/测试、未提交；临时回滚后已按 sha256 恢复，`git diff` 为空）
- 原始日志（审查会话产物，不在仓库内）：`G:/newcad/target/tmp/review_s7/`

## ① 判定

**有条件可信（默认构建下可信；作为当前 master 的合并请求，暂不可直接合并）。**

- 修复确实落在**实体/布尔健壮性层**，不是只在导出口拦截：构造入口（box/cylinder/extrude/revolve）与布尔入口都做了拒绝，导出层（`write_step` + `step_io` 写入器）只是第二道防线。
- 两条完成判据在我这边的复跑中**真红 → 真绿**（4 组独立回滚全部变红，恢复后 9+3 全绿），不是空测试；proven-red 的修复前日志与本次回滚复现一致（1,801 B FACETED STEP、27 B STL、15,452 B、vol −1000 等）。
- **阻塞项 3 条（见 ④ 的 B1/B2/B3，B3 为报告数字不实）**：
  1. `--features occt` 下 3 个新增 app 用例 **0 passed / 3 failed**（实测），且 AutoKernel 的 OCCT 回退会绕过本 WP 在解析内核入口新增的拒绝（`box(dx=-10)` 在 occt 构建仍 evaluate 200 并导出 STEP）。V3 §8 的 occt 门会红。
  2. 与**当前** master（`1db3c0a`）合并有 **5 处内容冲突 / 2 个文件**（`step_io.rs` 2 处，与 WP-S2 的 D17 表示诚实重构语义相交；`tessellator.rs` 3 处，与已入 master 的 WP-S6 S15 守卫重复）。REPORT §5.5 的"无冲突"只对 `78b17e3` 成立，已过期。
  3. REPORT §4 的 Gate-S 数字（"S02/S15 关联 23 条用例，修复前 lie 20 / pass 3"）无法从其引用的 `docs/evidence/gate_s/report_baseline.json` 复现（该文件里 S02/S15 关联行只有 15 条，且全部 lie）。
- 另有 1 条需 Lead 追认的范围问题：`tessellator.rs`（+302 行）不在 V3 §4.2 声明的 WP-S7 scope（`exact_boolean.rs`、`step_io.rs`）内，`exact_boolean.rs` 未动。

## ② 逐条判据复跑

命令均在 worktree 内、上述环境变量下执行；"计数"为默认构建实测。

| # | 判据 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | `zero_gap_intersect_exports_nothing` | `cargo test -j 1 -p aether-app --test wp_s7_degenerate_rejection -- --nocapture` | `test result: ok. 3 passed; 0 failed` | 通过 |
| 2 | `empty_solid_never_exports` | 同上 | 同上（两判据同文件 3 例） | 通过 |
| 3 | kernel 负向控制 9 例 | `cargo test -j 1 -p aether-kernel --test wp_s7_degenerate_rejection` | `ok. 9 passed; 0 failed; 0 ignored` | 通过 |
| 4 | kernel 全量套件 | `cargo test -j 1 -p aether-kernel` | 11 个目标：**63 passed / 0 failed / 0 ignored**（12 条 `test result` 行含 doctest） | 通过 |
| 5 | app 全量套件 | `cargo test -j 1 -p aether-app` | 15 个目标：**54 passed / 0 failed / 0 ignored** | 通过 |
| 6 | 格式 | `cargo fmt --all -- --check` | exit 0 | 通过 |
| 7 | occt 构建（新增用例） | `cargo test -j 1 --features occt -p aether-app --test wp_s7_degenerate_rejection` | **FAILED. 0 passed; 3 failed**；`-p aether-kernel --features occt --test ...`：9 passed（该文件直接调 `HybridGeometryKernel`，不受路由影响） | **不通过（阻塞 B1）** |

判据行为细节（默认构建，来自 `--nocapture` 输出）：
- 零间隙求交：`evaluate -> 422`，错误 `boolean_intersect('boolean_intersect') produced an empty solid: the operands do not overlap as bodies (disjoint, or touching with a zero-gap contact so the intersection encloses no volume) ... (base volume 8000 ... tool volume 8000)`；随后 stp/stl/igs 均 `409 {"error":"no evaluated solid is available to export"}`（WP-S1 的 stale-state 语义，不是 200）。
- 对照：真实重叠两 Ø50 圆柱 → `200`，体积 `19634.954085 mm³`（闭式 π·25²·10 一致）、STEP 13,014 B MANIFOLD、STL 33,093 B；普通 box → 200 + 15,604 B STEP。
- `box(dx=0)` / `cylinder(r=0)` → 422；STEP writer 对空实体/0 体积实体 → **0 字节**（无 `ISO-10303-21;` 头）；真实 box → 15,742 B。

## ③ 破坏性验证记录

对 `crates/aether-kernel/src/{tessellator,step_io}.rs` 做临时回滚（备份 + sha256 校验），跑目标用例，再 `cp` 恢复并 `sha256sum -c` 校验一致；恢复后 `git status --porcelain` 为空、`git diff` 为空。

| # | 回滚的 hunk | 目标用例 | 结果 | 关键输出 |
|---|---|---|---|---|
| 1 | `create_box` 的 3 个 `require_positive_dimension` + `validate_constructed_solid` + `step_io` 写入器 fail-closed 守卫 | `empty_solid_never_exports` | **RED**（exit 101） | `panicked at .../wp_s7_degenerate_rejection.rs:284`：zero-size box 求值返回 `200`（2885 B） |
| 2 | `boolean_op` 中的 `validate_boolean_result(...)` 调用 | `zero_gap_intersect_exports_nothing`；kernel `boolean_intersect_zero_gap_is_error` | **RED**（均 exit 101） | app：`evaluate -> 200`（12,871 B）→ `panicked :146`；kernel：`Ok(3)` → `panicked :27` |
| 3 | `extrude_polygon` 中的 `validate_profile_2d(...)` 调用（退化边/自交门） | kernel `degenerate_edge_is_rejected_with_location`；app `degenerate_and_negative_geometry_is_rejected` | **RED**（均 exit 101） | kernel `panicked :102`（`Ok` 而非 `Err`）；app `panicked :449`（bow-tie 未被拒） |
| 4 | 仅 `step_io::compile_brep_solid_to_stp_string_colored` 的 fail-closed 守卫 | kernel `step_writer_refuses_degenerate_bodies`；app `empty_solid_never_exports` | **RED**（均 exit 101） | kernel `panicked :227`（空实体重新产出 1,741 B）；app `panicked :343` |
| 恢复 | 全部恢复 | 两个测试文件 | **GREEN** | kernel `ok. 9 passed`；app `ok. 3 passed`；`sha256sum -c` 全 OK，worktree tracked 文件 0 改动 |

结论：四条红线（空实体构造门、布尔空结果门、退化 profile 门、写入器 fail-closed 门）都与测试真绑定，不是"测试自己证明自己"。

## ④ 问题清单（按严重度）

### B1（阻塞，最严重，实测）occt 构建：新增 app 用例 3/3 红，且 OCCT 回退绕过解析内核的新拒绝

`cargo test -j 1 -p aether-app --features occt --test wp_s7_degenerate_rejection` → **0 passed / 3 failed**：

- `empty_solid_never_exports`：`box(dx=0)` 返回 422，但原因是 OCCT 的 `create_box: extents must be non-zero (OCCT raises on a degenerate box), got (0, 10, 10)`，不含断言要求的 "positive" → `panicked :292`。
- `zero_gap_intersect_exports_nothing`：422，但 `AutoKernel` 回退到 OCCT 后错误文案是 `boolean_op: the OCCT redo failed: boolean produced no solid (op=BooleanIntersect ...): the tool consumed the base ...`，不含断言要求的 "empty/zero/overlap" → `panicked :162`（产品行为诚实，是**测试文案绑定单后端**）。
- `degenerate_and_negative_geometry_is_rejected`：**`box(dx=-10)` 在 occt 构建 evaluate 200**（AutoKernel "Evaluated 1 step(s) on AutoKernel"），`panicked :390`。
  - 我用 `--features occt` 二进制 `--serve 7918` 直接复核：`box(dx=-10)` → **200，volume=+1000 mm³，export STEP 200 / 15,386 B**；这就是 S15 的"负尺寸被接受并导出"在 occt 路径的复现。`box(dx=0)`、`cylinder(r=0)`、bow-tie、`extrude(distance=-10)` 在 occt 构建为 422（前三个是 OCCT/Analytic 自己的错误文案）。
  - 机制：`crates/aether-kernel/src/auto_kernel.rs:412-425` 的 `create_box` 在解析内核返回 `Err` 后**无条件回退 OCCT**；`crates/aether-kernel-occt/src/primitives.rs:17-27` 的 OCCT `create_box` 只拒绝 `dx==0`/非有限，不拒绝负值 → 解析层新增的 S15 门在 occt 构建被绕过。
  - 与 REPORT §5.1 的"occt 回退路径仍会收敛到 OCCT 自身错误"不符（负 box 反例）。
  - 影响：V3 §8 的 occt 套件门（exit 0）不通过；若 Lead 决定只在默认构建验收，需要显式把该 WP 的 app 用例/能力声明限定到默认构建，并接受"occt 构建下 S15 负尺寸仍可能被接受"的残留（或另开 WP 修 AutoKernel 的"校验错误不应回退"）。
- 注意：合并当前 master 后，WP-S6 的 evaluator 层 `positive_dimension` 校验（`crates/aether-lang/src/evaluator.rs:665-667,733-735`）会先把 `box(dx=-10)`/`box(dx=0)` 拦在求值器（文案含 box/radius/positive），可能掩盖上述 2 条；但 `zero_gap_intersect_exports_nothing` 的文本断言仍会撞上 AutoKernel→OCCT 的回退文案，**合并树上的 occt 门必须实测**（本次未在合并树验证，见 ⑤）。

### B2（阻塞）与当前 master 的合并冲突（审计时 master `1db3c0a`）

`git merge-tree --write-tree --messages 1db3c0a task/WP-S7` → exit 1：

- `crates/aether-kernel/src/tessellator.rs`：**3 处冲突**，均在与 master 已入的 WP-S6 S15 守卫同一位置：
  - `create_box`（master 版：`if !dx.is_finite() || ... || dx <= 0.0`，错误文案 `create_box: extents must be finite and positive, got (...)`）；
  - `create_cylinder`（master 版直接内联有限/正检查 + center/axis 有限检查）；
  - `extrude_polygon`（master 版 `distance` 正检查；本分支另有 `validate_profile_2d`/draft 门）。
  两边语义重复、文案不同；REPORT §4（`REPORT.md:34`）"与 WP-S6 分层，不冲突"在当前 master 上不成立（WP-S6 已把同类检查加到**同一函数**）。
- `crates/aether-kernel/src/step_io.rs`：**2 处冲突**，与 master 上 WP-S2 的 D17 表示诚实重构语义相交：
  - 文件头：master 新增 `StepExport`/`RepresentationHonesty`/`FACETED_EXPORT_DEGRADED_MARKER`，本分支在同位置新增 `validate_step_exportable_solid`（"都新增"型冲突）；
  - `compile_brep_solid_to_stp_string_colored`：master 已改为 `self.compile_brep_solid_to_stp_parts(solid, rgb).0`（新增 `compile_brep_solid_to_stp_with_honesty`/`_parts`），本分支的 fail-closed 守卫插在旧函数体入口 → 解决时必须把守卫搬进/包住 `_parts` 路径，否则要么丢守卫、要么丢 D17 诚实字段。
- REPORT §5.5（`REPORT.md:141`）"`git merge --no-commit --no-ff master` 无冲突"只对 `78b17e3` 成立（我当时也复算：对 `78b17e3` merge-tree exit 0）；master 在审查期间连续前进了 `42a3eed→8fffb25→1db3c0a`，该证据已过期。
- 缓解事实：WP-S6 与本分支的 tessellator 冲突在**任一保留方案**下都能满足两边测试断言（S6 文案含 "positive"，本分支文案含 "positive"/"box"/"radius"/"distance"）；tessellator 冲突属机械去重，step_io 冲突才是需要设计的语义整合。

### B3（阻塞，报告诚信）REPORT 的 Gate-S 数字与仓库证据不符

`docs/evidence/waves/WP-S7/REPORT.md:116-117` 称"Gate-S baseline 中与 S02/S15 关联的 23 条用例修复前为 lie 20 / pass 3（默认+occt 两构建，见 `docs/evidence/gate_s/report_baseline.json`）"。实际按该文件复算：

- `report_baseline.json` 中 `register_ids` 含 S02/S15 的行 = **15**（含 default/occt 两构建），verdict 全部 `lie`（15/15），总账 `pass 49 / refused 4 / lie 78 / unknown 7`；
- master 侧 v2 baseline（`report_baseline_v2.json`）同样 15 行：`lie 11 / pass 4`；
- 任何口径都复现不出 23 / lie 20 / pass 3。该引用不可核验，属报告事实错误（不是代码缺陷）。

### B4（需 Lead 追认）写范围越界

- V3 §4.2 WP-S7 声明 scope = `crates/aether-kernel/src/exact_boolean.rs`、`crates/aether-kernel/src/step_io.rs`；实际改动 = `tessellator.rs`（+302）、`step_io.rs`（+62）。
- `exact_boolean.rs` 未动。技术上选点正确：`tessellator.rs` 里的 `HybridGeometryKernel` 的构造/布尔 trait 入口是唯一汇合点（`exact_boolean.rs` 的 `boolean_exact_brep` 只是被调用的子路径，BSP 兜底在 `brep.rs`，只在 `tessellator.rs::boolean_op` 之后才能统一判空）；若改在 `exact_boolean.rs` 会漏掉非精确路径。
- 但按 V3 §4 "写范围外的改动一律拒绝合并"，需要 Lead 显式追认 scope 勘误（或把本 WP 重标为 `tessellator.rs`+`step_io.rs`），否则属违规合并。

### B5（条件）四件套第 4 件 Gate-S 用例缺失

分支没有新增 `tools/gate_s/cases/WP-S7_*.json`（V3 §3 第 4 件）。REPORT §4（`:115`）称"按任务书，Gate-S 用例由后续统一补录任务负责"——本仓库内无该任务书可核。现有 `c_honesty.json` 已有 S02/S15 关联用例（`C-AUDIT-S02-empty-export` 等 15 个 case-build 行），且按 `tools/gate_s/model.py::check_empty_result_not_exportable`/`judge` 规则推断：修复后该 case 的 evaluate 为 4xx（无 snapshot）→ `volume is None` → 断言直接 ok，应转 pass；`C-SILENT-*`（must_fail）应为 clean 4xx → pass。但 Gate-S 属 Lead 门禁（V3 §8 "代理不许自己跑"），我**没有实跑**。需 Lead 确认豁免或补用例并复跑。

### B6（设计/文档）零间隙判定口径：单一体积阈值、不可配置、无用户文档、两处阈值不一致

- 判定不是"距离容差"，而是**结果体积阈值**：`tessellator.rs:47` `const MIN_SOLID_VOLUME_MM3: f64 = 1e-9;`，用于构造（`:183` `volume_mm3 <= MIN_SOLID_VOLUME_MM3`）与布尔结果（`:234` `abs() <= MIN_SOLID_VOLUME_MM3`）；空集（无顶点/面/三角面）单独判。
- 导出前置 `step_io.rs:23-66` 用 `volume_mm3 <= 0.0`（`:41`），**没有** 1e-9 裕度：体积 (0, 1e-9) 的直构实体能过写入门但过不了内核门；上限只由内核拦住，属内部不一致（当前产品路径不可达，但 API 层面不闭合）。
- 无配置项（无 env/参数/参数文档）；代码注释（`:28-45`）解释了"体积=0 不是实体"，但"零间隙=空交集"的**用户语义**只写在 REPORT §5.2，未进 README/CAPABILITY_SCOPE；S02 是"可 Err 或明确语义"的二选一，本 WP 选了 Err，属于用户可见语义变更，应文档化。
- 误杀实测（重点）：**未发现合法薄件/小间隙件被误杀**。`docs/evidence/deep_test/models/` 抽查 + 构造探针（默认构建，均 200 且 STEP/STL 导出非空）：`s01_shaft`（122,734.5163）、`s02_bracket`（545,202.14）、`s05_sheetmetal`（2 mm 板，33,326.30）、`s09_tube_rhs`（40×40×2 管，304,000）、`s10d_asm_interf`（正过盈装配，94.4363，与 matrix oracle 一致）、0.01 mm 薄板（4.0 mm³）、0.01 mm 立方（1e-6 mm³）、0.001 mm 小过盈求交（0.4 mm³）、顺时针 profile 拉伸（4,000）、revolve 180°/360°（6,031.86/12,063.72）、draft 30°、1000 mm 大件。
- 过松风险（未验证）：BSP 近切/相切曲面布尔可能产生体积 >1e-9 的残渣 sliver，从而漏判；本 WP 未加曲率/接触面判据，测试也未覆盖（列入 ⑤）。
- 另：`s10c_asm_clearance`（matrix 里的"小间隙装配件"）现在 **422**——因为它最后一步就是用 `boolean_intersect` 做"无干涉检查"，空交集按 S02 新语义 = Err。这是**计划语义**（Gate-S v2 也把 A-S10c-default 记 lie，应转 refused/pass），不是容差误杀；但它移除了"用空交集当间隙检查"的用户工作流（REPORT §5.2 已提示需另开工具/API 表达"过盈体积=0"），需要 Lead/产品定夺并写进文档。

### B7（minor）新增拒绝面超出 S02/S15 审计案例，且无对应测试

- `revolve` 新增 `angle_deg > 360` 拒绝（`tessellator.rs:302`）、`extrude` 新增 `|draft_deg| >= 89` 拒绝（`:475`）；S02/S15 审计案例里没有这两类，现有测试也未覆盖（只测了 revolve angle 非法值？没有；draft 89 没有）。当前代码库里无 README/模型用到 >360° 多圈螺旋，风险低，但属未声明行为收紧，建议在 REPORT §4 明列。

### B8（minor）`compile_assembly_to_stp_string` 的 fail-closed 是静默空串

`step_io.rs:816-829`：任一装配实例通过不了 `validate_step_exportable_solid` → 整个装配返回**空字符串**，无错误通道。demo builders（`crates/aether-app/src/chassis.rs:2972`、`porsche911.rs:1671`、`turbofan_engine.rs:1852`）直接 `fs::write` 该字符串，若某实例退化会静默写出 0 字节"统一 STEP"（报告里的 `unified_step_bytes` 会变成 0 但流程不失败）。产品 HTTP 路径走 `write_step`（会 Err→502），且现有 demo 件均为正体积，故不是 S 类谎言；但内部 API 没有 Result，建议后续 WP 改成显式错误。

### B9（minor）app 判据对"导出层"的证明是间接的

`zero_gap_intersect_exports_nothing` 的 409 来自 WP-S1 的"evaluate 失败清 stale state"（`crates/aether-app/src/server.rs` 未改，S1 语义原样复用），不是新增写入器守卫；"退化实体绝不产出 STEP 字节"由 `empty_solid_never_exports` 直接调 writer 的 C 段覆盖（`:330-343`）。这是合理分层，但报告不应表述成"端到端证明了导出器拒绝"。

### 其他核对（通过项）

- 与 WP-S1 状态码语义一致：evaluate 失败 `422 application/json` + reason；导出 `409`（no evaluated solid）；无 200 假成功、无 500 裸崩；错误体不含 `ISO-10303-21;`/`FACETED_BREP`。
- 既有测试 0 修改/0 删除/0 ignore/0 容差放宽：`git diff master...HEAD` 对既有测试文件无 hunk，新增仅 2 个测试文件；diff 共 0 行删除（`--numstat`：tessellator 302/0、step_io 62/0）。
- 契约未触碰（`aether-contracts`、`T15.0b_contract.md` 未动）；`tools/gate_s/**` 未触碰。
- proven-red 可信：`test_run_before_fix_app.log` 里有 1,801 B FACETED STEP / 27 B STL、`box(dx=0)` 200 + 15,452 B；kernel 日志 `1 passed; 8 failed`（通过的正是 union 零回归控制例）；与我的回滚复现一致。
- REPORT §2 的套件计数准确：kernel 63（54 既有 + 9 新）、app 54（51 既有 + 3 新）；`cargo fmt` 绿。
- 证据提交本身干净：`c4380b1` 仅新增 `docs/evidence/waves/WP-S7/**`，未夹带源码改动。

## ⑤ 未验证处（明确不猜）

1. **合并后行为**：未在"master + WP-S7 冲突解决后"的树上跑判据/全量/occt。B2 两文件 5 处冲突的解决质量、`step_io` D17 与 S02 守卫的整合方式，必须由 Lead/实现者在合并树上验证。
2. **合并树上的 occt 门**：本分支 occt 3/3 红（已实测）；合并 master 后 WP-S6 evaluator 可能修掉 2 条，但 `zero_gap_intersect_exports_nothing` 的文案断言是否仍红取决于 master（K3 后）`AutoKernel` 的布尔回退路由——未实测。
3. **Gate-S 实跑**：属 Lead 门禁，本次仅按 `model.py` 规则推断 S02/S15 用例应转 pass/refused，未运行 `run.py`。B3 的 23/20/3 数字我也无法从任何仓库内基线复现。
4. **近切/相切曲面布尔**：体积阈值 1e-9 mm³ 对 BSP sliver 是否偏松，未构造实验；曲面相交的 near-tangency 场景不在新增测试覆盖内。
5. **occt 全量套件**：只跑了 `wp_s7_degenerate_rejection` 一个文件（其 3 例全红），未跑 occt 全量（时间/并发限制）。
6. **`s10c_asm_clearance` 语义变更的下游影响**：只确认它现在 422；DSL/文档/前端是否有专门依赖"空交集=成功"的调用方未普查。
7. **REPORT 中标注"后续统一补录"的 Gate-S 任务书**：仓库内不可见，无法核验该豁免是否真实存在（B5）。
8. **os 级并发干扰**：审查期间有其它代理在同一 worktree/target dir 上跑 cargo（出现 build lock 等待、REPORT/HEAD 在我审计中新增提交 `c4380b1`）；我的最终计数是在无冲突的干净 HEAD 上重跑所得（kernel 63 / app 54 / 判据 9+3），但 `docs/evidence/waves/WP-S7/test_run_after_fix_kernel_suite.log`（实现者日志）里缺少 master 上后续出现的 WP-S6/WP-K3 测试属正常（其基线是 `b29d38f`），不作为问题。
