# WP-K10 审查报告（独立审查代理）

- 审查对象：分支 `task/WP-K10`（worktree `G:/newcad/.worktrees/WP-K10`），tip `efcde07`；merge-base `master @ cd3e41b`（审查期间 master 前进到 `67224f2`，见 §⑤-6）。
- 审查者：`rev-k10`（无项目历史记忆），日期 2026-12-06。
- 方法：读代码判根因 + 复跑判据 + 破坏性验证（临时改代码后 `git checkout` 级恢复，全程未提交；每次恢复后 `git status --porcelain` 为空）+ 独立交叉验证（闭式解手算、STEP 字节结构审计、用项目自己的 OCCT 导入器重解析）。
- 红线遵守：未改代码/测试、未提交；只新增本文件 `docs/evidence/waves/WP-K10/REVIEW.md`。

---

## ① 判定

**不可信（阻塞项 1；另有 3 条应在合并前收口的非阻塞问题）。**

- 核心几何与体积工作**成立**：闭合抽壳的解析 B-Rep（外层继承 + void 层）、`148000+4000π` 与 `64384/5096π` 体积、F08 分轴可行性规则、F01 的"外边界继承而非重写未抽壳原体"均经代码阅读、破坏性验证与独立数值复核确认。
- **阻塞项 P0**：WP 的主交付物——`BREP_WITH_VOIDS` STEP 导出——写出的 `ORIENTED_CLOSED_SHELL` 实例**缺派生属性占位符 `*`**（`step_io.rs:981` 写成 3 参数，ISO 10303-21 要求 4 参数），文件**不符合 Part 21**；用项目自己的 OCCT STEP 导入器读取该文件会**段错误（0xC0000005 / SIGSEGV）**，而不是得到实体。即 R09 声称的"可被下游消费的解析 B-Rep"在提交状态下不成立。
- 该缺陷**未被判据发现**：`shell_with_holes_step_is_manifold` 只用自写的轻量 STEP 文本解析器数实体名、数边配对（`wp_k10_shell_brep.rs:140-194, 300-310`），不校验实体参数个数/朝向，也不做真实 STEP 重解析；体积取自内存 `solid.volume_mm3`（`:229-234`）而非 STEP。测试"绿"证明不了文件可被 CAD 读取。
- 关键交叉证据：把那一行补成 `ORIENTED_CLOSED_SHELL('',*,#964,.F.)`（只改生成文件、不改仓库代码）后，同一 OCCT 导入器立刻读出 `box shell = 64384.000000000`、`带孔壳 = 160566.370623334`（相对闭式解 `5.59e-11`）——**几何是对的、错的是实体语法**。OCCT 自己写同类实体时为 `ORIENTED_CLOSED_SHELL('',*,#346,.F.)`（4 参数），可作规范侧对照。

结论口径：若 Lead 认为"1 行修复 + 补一条独立重解析判据"可在合并前完成并复跑，则本 MR 可转为"有条件可信"；按当前提交内容，**不应合并**。

---

## ② 判据复跑表

环境照抄任务书（`PATH`/`TMP`/`TEMP`/`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K10`/`OCCT_ROOT` 预置，`cargo -j 1`，输出重定向后再读）。

| 判据 | 命令 | 实测 | 结论 |
|---|---|---|---|
| `shell_with_holes_step_is_manifold` | `cargo test -j 1 -p aether-kernel --test wp_k10_shell_brep` | `running 3 tests` → `test result: ok. 3 passed; 0 failed`（log `rev_k10_criterion.log`） | 绿（但见 P1：测试不足） |
| `shell_volume_matches_closed_form` | 同上 | 同上 3 passed | 绿 |
| `open_top_shell_is_allowed` | 同上 | 同上 3 passed | 绿 |
| kernel 全量 | `cargo test -j 1 -p aether-kernel --no-fail-fast` | 25 个 target / **95 passed / 0 failed**（与 REPORT 一致） | 绿 |
| fmt | `cargo fmt --all -- --check` | exit 0 | 绿 |
| clippy | `cargo clippy -j 1 -p aether-kernel --all-targets -- -D warnings` | exit 0 | 绿 |
| 既有测试数 | `git grep -h '#\[test\]' master/HEAD -- 'crates/aether-kernel/**'` | master 124 → HEAD 127（+3 新测试，0 `#[ignore]`） | 与声称一致 |
| 契约 diff | `git diff master...HEAD -- crates/aether-contracts tools/gate_s` | 空 | 0 改动（属实） |

独立数值复核（我自己算，不用产品自报）：

| 量 | 闭式推导 | 结果 | 是否一致 |
|---|---|---|---|
| 带孔盒壳 100×80×50、Ø20 通孔、t=5 | 外边界=400000−5000π；内腔=90·70·40−π·15²·40=252000−9000π；壳=外−内 | `148000+4000π = 160566.37061435918` | ✅ 与声称 `160566.370614359` 一致 |
| 盒壳 100×80×50、t=2 | 400000−96·76·46 | `64384` | ✅ |
| 圆柱壳 R=20，H=50，t=2 | π(20²·50−18²·46)=5096π | `16009.556162693585` | ✅（REPORT:39 写的 `16,009.6605` 是笔误，见 P2-3） |
| 开顶盒壳 t=30/35/39 | 400000−(100−2t)(80−2t)(50−t) | `384000 / 395500 / 399516` | ✅ 精确命中 |
| 开顶 2mm 板 t=1.5 | 16000−97·77·0.5 | `12265.5` | ✅ |

README 中"体积=闭式解"的说法成立：该值来自 `tessellate_exact_brep_to_solid` 对**精确 B-Rep 的解析散度积分**（平面精确面积；曲面 Gauss ��分），不是 40-gon 网格。但**不是从 STEP 重解析得到**（见 P1）；我的独立重解析是在修正 P0 语法后才做的。

---

## ③ 破坏性验证记录

基线：`HEAD=efcde07`，工作区干净。每次只改 1 处，跑 `--test wp_k10_shell_brep`，随后从 `G:/newcad/target/tmp/k10rev/*.orig` 恢复，并确认 `git status --porcelain` 为空、判据复绿。

| # | 回滚的 hunk | 结果 | 结论 |
|---|---|---|---|
| M1 | `tessellator.rs:832-838` 整个 `closed_shell_exact_brep` 钩子 → 旧逻辑 `solid.exact_brep = None` | `shell_with_holes_step_is_manifold` 红：`measured volume 160514.757203218 … relative error 3.214e-4 > 1e-6`；`shell_volume_matches_closed_form` 红：`the planar closed shell must carry an exact B-Rep` | 判据对"壳归属/解析化"敏感；且**逐位复现** `proven_red_baseline.log` 的数值与文案，说明 proven-red 记录真实 |
| M2 | `healing.rs:738` 把分轴规则改回全局 `walls = 2.0`（复现 F08 的 `2t<min_extent` 误杀） | `open_top_shell_is_allowed` 红：`t=30` 被拒，`F08 regression: … axis 2 spans 50.000000 mm, 2 side(s) offset, so the walls would need 60.000000 mm` | 判据对"开顶合法/误杀"敏感；分轴规则是承重的 |
| M3 | `step_io.rs:963` 改 `if false`（不写 `BREP_WITH_VOIDS`/void 壳，退回按 body 分区写 `MANIFOLD_SOLID_BREP`） | `shell_with_holes_step_is_manifold` 红：`a solid with an internal void must be written as BREP_WITH_VOIDS` | 判据对"STEP 里是否存在 void 壳"敏感 |
| M4 | `healing.rs:1031-1039` 把 `shell_surface_normal` 符号修复改回 `shell_signed_distance` 的已定向法向（r−t 的旧 bug） | `shell_with_holes_step_is_manifold` 红：体积退回 `160514.757203218`（因为 void 的 coalesce 自审未过 → `closed_shell_exact_brep` 返回 `None` → 诚实回退网格路径，**没有**导出错体） | 符号修复承重；且回退行为是"拒绝而非出错体"，这点是加分项 |
| M5（STEP 真实可用性） | 不改仓库代码；把 WP 生成的文件里 `ORIENTED_CLOSED_SHELL('',#964,.F.)` 补成 `ORIENTED_CLOSED_SHELL('',*,#964,.F.)` 后用项目 OCCT 导入器读 | 未修正：进程 **exit 0xC0000005（STATUS_ACCESS_VIOLATION）**，无错误返回；修正后：盒壳 `64384.000000000`、带孔壳 `160566.370623334`（rel `5.59e-11`） | **P0 的直接证明**：文件不可被 CAD 读取；几何正确 |

补充对照（同样用项目 OCCT 导入器，未改仓库）：
- 对照组 1：普通盒子/带孔盒子的 `MANIFOLD_SOLID_BREP` 导出 → 读回 `399999.999999999884` / `384292.036741623771`，正常。
- 对照组 2：用 OCCT 自己造"盒中完全封闭空腔"并导出 → OCCT 自己写 `#345 = ORIENTED_CLOSED_SHELL('',*,#346,.F.)`（4 参数），再读回 `392000.000000000`，正常 → 说明 OCCT 支持 `BREP_WITH_VOIDS` 读取，WP 文件的崩溃是文件问题，不是读器能力问题。
- 单壳孤立验证：把 WP 文件的外层壳单独写成 `MANIFOLD_SOLID_BREP` → 读回 `400000.0`；把 void 壳单独写成 `MANIFOLD_SOLID_BREP` → 读回 `335616.0`（=96·76·46），说明**两个壳各自都是合法可读的实体**，出问题的正是 `ORIENTED_CLOSED_SHELL` 实例参数。
- 注：OCCT 读回后 `watertight=false` 是多壳体的已知假阴性（`SolidMetricsContract` 文档注明），不是缺陷。

---

## ④ 问题清单（按严重度）

### P0（阻塞，必须修）：`BREP_WITH_VOIDS` 的 `ORIENTED_CLOSED_SHELL` 实例不合规 → 项目自己的 STEP 导入器段错误

- 位置：`crates/aether-kernel/src/step_io.rs:981`
  `let oriented_id = self.push_entity(format!("ORIENTED_CLOSED_SHELL('',#{},.F.)", void_shell_id));`
- 问题：`ORIENTED_CLOSED_SHELL` 是 `closed_shell` 的子类型，并把继承属性 `cfs_faces` 重声明为 DERIVE；Part 21 实例中该派生属性必须写 `*` 占位，即应为 `ORIENTED_CLOSED_SHELL('',*,#964,.F.)`。当前 3 参数版本使实体参数错位。
- 实证：项目 `aether-kernel-occt`（OCCT 8.0.1，静态链接）导入该 STEP → `STATUS_ACCESS_VIOLATION`；同环境读 OCCT 自己的 4 参数 `BREP_WITH_VOIDS` 与 WP 的两个壳各自的 `MANIFOLD_SOLID_BREP` 都正常。修正该一行后（不改仓库，只改生成的文件）OCCT 读回体积 `64384.000000000` / `160566.370623334`，与闭式解相对差 `5.59e-11`。
- 影响：R09 的"下游可消费"目标失败；`Gate-S` 的 `parse_step` 也识别不了（WP 已披露），因此现有任何门都拦不住；`aether-app/tests/export_roundtrip_gate.rs:260-273` 只按字符串接受 `BREP_WITH_VOIDS`，同样拦不住。
- 建议修复（由作者做，我不改）：`ORIENTED_CLOSED_SHELL('',*,#{},.F.)`；并补一条**独立重解析**判据（见 P1）。

### P1（阻塞项的判据缺口，修 P0 时应同时补）：判据没有证明"STEP 可读/合规"

- `crates/aether-kernel/tests/wp_k10_shell_brep.rs:140-194`：`assert_shell_is_closed` 只按 `ORIENTED_EDGE` 方向做每条边 1 正 1 反统计；**不纳入** `ADVANCED_FACE.same_sense`、`FACE_OUTER_BOUND.orientation`，也不校验实体参数个数，因此 3 参数的坏 `ORIENTED_CLOSED_SHELL` 照样通过。
- `:300-304`：只 `assert_eq!(count_entity("ORIENTED_CLOSED_SHELL"), 1)`，不校验参数表。
- `:229-234`：体积取内存 `solid.volume_mm3`；STEP 只做"字符串包含 + 实体计数 + 边配对"，没有真实读回。REPORT.md:38 的"测试内解析 STEP 字节核对"仅指上述轻量解析，不代表合规/可读。
- 建议：加一条 witness，用 `aether-kernel-occt` 的 `GeometryKernelTrait::read_step()` 把导出字节读回并断言体积 1e-6（或至少在 Gate-S 用例里用真实读器）。这条会直接变红并抓住 P0。

### P2（声称口径，非阻塞，应改 REPORT 措辞）

1. **F08 重复计数/归因不准**：register 里 F08 已是 `fixed_in_15A`（OCCT 通道 `aether-kernel-occt/tests/fatal_defects.rs:769 open_top_shell_feasibility_is_per_axis`）。master 的纯 Rust `healing.rs` 本来**没有**任何可行性前置条件，故 `t=30/35/39` 在 master 上本来就是 Ok（`proven_red_baseline.log` 中该测试只在 2mm 板 t≥2 处红，t=30 处未红）。本分支做的是"新增纯 Rust 前置条件时按分轴写、不复现 F08"，并把 t=40/薄板纳入 Err；这不是新修 F08。REPORT.md:86 把 F08 计入 `fixed` 属重复计数（分轴规则本身经 M2 验证正确）。
2. **"resolved F05 类"过宽**：`healing.rs:709-747` 只看 bbox 跨度（开轴 t<extent、闭轴 2t<extent），并不检查局部壁厚。我的探针：10mm 壁厚的圆筒（R20/r10），闭合抽壳 `t=5/6`（侵蚀为空、物理上不可能）仍返回 `Ok`，体积 `38463.890981870 / 44203.828894963`（原体 `47123.889803847`），既不是原体也不是合法常数壁厚壳，且 `exact_brep=None`。该行为在 master 上同样存在（新前置条件 2t=10/12 < 40/50 必然放行，无新增代码介入），属**既有**残留；但 REPORT.md:17/87 的"t≥最小壁厚→Err / F05 类 resolved"表述比代码实际覆盖范围大，应改成"bbox 跨度级"。
3. REPORT.md:39 数字笔误：`5,096π` 应为 `16,009.5562…`，文中写成 `16,009.6605`（测试用公式算，无功能影响）。
4. F01 也已 `fixed_in_15A`（T6 口径：诚实降级），本分支真正新增的是 R09；REPORT.md:86 把 F01 再计一次 `fixed`，建议在口径里注明"F01 为 15A 已修的'不写错体'之上补解析表示"。

### P3（流程/范围，非阻塞，需 Lead 明确签字）

- 写范围超出 PLAN_V3 §4.3 的 `crates/aether-kernel/src/exact_features.rs` 一行与本次审查允许清单（exact_features/exact_brep/step_io）：实际改了 `exact_brep.rs / healing.rs / step_io.rs / tessellator.rs`（REPORT.md:6-7 已声明理由：抽壳实现在 `healing.rs`、B-Rep 转换在 `tessellator`/`exact_brep`）。**未**改既有测试/断言/容差（+3 新测试）、未碰契约、未碰 `tools/gate_s/**`、未改 Gate-S 基线——这些均经 diff 核实。请 Lead 在合并记录里显式接受该 scope。

### P4（相邻既有缺陷，非本 WP 引入，建议开后续单）

- 对"已经抽过壳的体"再做一次 `apply_shell` 会 panic：debug 溢出在 `crates/aether-kernel/src/brep.rs:461`（`QuantizedVertex(q.0 + dx, …)`，来自 healing 生成 NaN/Inf 顶点），发生在 K10 钩子之前；master 同样路径存在。K10 之后"抽壳体带解析 B-Rep"是显式状态，"壳的壳"会更常见，建议后续单修。
- 同上的局部壁厚不可行（P2-2）也建议并入后续。

---

## ⑤ 未验证 / 无法验证

1. **外部 CAD 读取**（CATIA/SolidWorks/FreeCAD 等）未测：环境只有项目自己的 OCCT 静态链接导入器。按该导入器结论（段错误）已足以判 P0；外部读器只会更严格或至少同样失败。
2. **AP214/AP242 官方 EXPRESS schema 校验**未做（无 schema 校验器）：合规性结论来自 Part 21 参数语法 + OCCT 自身写/读对照（OCCT 写 4 参数、读 4 参数成功，读 3 参数崩溃）。文件头 `AUTOMOTIVE_DESIGN … 214` 与 `AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF` 均正确，`BREP_WITH_VOIDS/CLOSED_SHELL` 用法本身正确，错的是 `ORIENTED_CLOSED_SHELL` 参数表。
3. **应用层 `aether-app/tests/export_roundtrip_gate.rs` 未运行**（aether-app 全量 OCCT 构建较重）：仅代码检阅——其 shell 用例是开顶（未变路径），且对 `BREP_WITH_VOIDS` 只做字符串接受；因此它不会发现 P0，也不会因本 WP 回归（但属"没被验证"）。
4. **WP-S11 多体**：kernel 内 `disjoint_union_of_2_has_2_shells`、`shell_count_equals_solid_count` 在 95 passed 中通过；`void_shells` 只有 `add_flipped_void_shell` 一个生产者（全仓 grep），无 void 时 writer 走原分支，故对既有单件/多体导出无字节路径变化——属代码级确认，未做 app 级 PNG/STEP 对比。
5. **"壳的壳"/布尔/倒角作用于 K10 抽壳体**：未测（探针在 healing 阶段先 panic，见 P4）；K10 的 `exact_brep` 进入其它特征后的行为不在本 WP 判据内。
6. **基线时点**：本次结论针对 merge-base `master cd3e41b`（任务书给定）；审查期间 master 已前进到 `67224f2`（WP-S9 合入），分支尚未包含它。合并前需 merge/rebase 最新 master 并重跑 §② 全部判据（尤其 kernel 95 与 occt 门）。
7. **OCCT 后端 R09**：`--features occt` 的抽壳仍不产出 `exact_brep`（REPORT §5.3 已自认）；我未跑 occt 后端抽壳判据（本 WP 判据在默认后端）。仅跑了 `aether-kernel-occt` 的 `io::step_schema_ap242::occt_step_declares_ap242_and_roundtrips`（绿，rel `2.9e-16`）作为 AP242 读器可用性对照。
8. **自带"未做"声明核对**：开面（托盘）抽壳仍 `FACETED_BREP`、Gate-S `parse_step` 不识别 `BREP_WITH_VOIDS` 两项均属实（代码/仪器核实），未见把"未做"说成"已做"；但"STEP 化完成"的隐含口径因 P0 实际未达成。

---

## 附：判据复跑关键输出（原样摘录）

```
running 3 tests
test open_top_shell_is_allowed ... ok
test shell_volume_matches_closed_form ... ok
test shell_with_holes_step_is_manifold ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

```
# 25 个 target 汇总：95 passed / 0 failed（exit 0）
```

M1（回滚壳归属）原样输出（与 proven_red 数值逐位一致）：

```
closed shell of a 100x80x50 box with a Ø20 bore: measured volume 160514.757203218 mm^3
vs closed form 160566.370614359 mm^3 (relative error 3.214e-4 > 1e-6)
the planar closed shell must carry an exact B-Rep
```

M5（OCCT 读 shipped 文件 / 修正 1 个字符后读）：

```
# 未修正（WP 提交态）：process didn't exit successfully: … (exit code: 0xc0000005, STATUS_ACCESS_VIOLATION)
# 修正 ORIENTED_CLOSED_SHELL('',*,#964,.F.) 后：
closed box shell   -> Ok volume=64384.000000000
closed drilled shell -> Ok volume=160566.370623334   (closed form 160566.370614359, rel 5.59e-11)
```
