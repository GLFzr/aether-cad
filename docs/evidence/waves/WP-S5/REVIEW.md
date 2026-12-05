# WP-S5 独立审查报告（A01 拔模角 √2 系统误差）

> 审查代理：`rev-s5`（无项目历史记忆，不认识作者）
> 审查对象：分支 `task/WP-S5`，worktree `G:/newcad/.worktrees/WP-S5`，HEAD `a8aea6d`，基线 `master @ 0f8e5cc`
> 被审内容：`git diff master...HEAD`（5 个代码/测试文件 + 7 个证据文件，809 insertions / 21 deletions）
> 审查依据：`docs/PHASE16_HANDOVER.md` §4.5 模板；`docs/NEXT_ROUND_PLAN_V3.md` §3 / §4.2 WP-S5 行 / §5.2 红线
> 审查手法：读代码判根因 → 逐条复跑判据 → 破坏性回滚（红/绿）→ 期望值物理性独立复算
> 审计对仓库的影响：**零**。无提交、无改代码/测试（仅按 §4.5 第 3 条临时回滚 hunk 做破坏性验证，并已逐字节恢复，见 §3 末尾；`git status` 干净、HEAD 未变）

---

## ① 判定

**有条件可信**（代码与判据层面：**0 条阻塞性缺陷**；两条条件均为交付物/流程层面，不是"修错了"）。

三条核心判据（§4.2 WP-S5 行）我全部独立复现通过，且破坏性回滚 100% 变红：

| 核心问题 | 结论 |
|---|---|
| 改动是否命中根因（顶点沿对角线内缩 → atan(tanα/√2)） | **命中根因**，不是压症状（证据见 §附录B） |
| `brep.rs` 与 `exact_boolean.rs` 两处副本是否都改、公式是否真的按面法向 | **两处都改**，且共用同一个新 helper；公式确为面法向（`n·out1 = n·out2 = 1` 的边线交点），不是角平分线 |
| `draft=0` 路径是否保持 | **保持**：helper 在 `offset == 0.0` 处早退返回 `p`（位级），测试亦钉住 400000 mm³ + 0° 直壁 |

**合并前条件（2 条，均非"代码不成立"）**

- **C1（交付物）**：V3 §3 四件套的第 4 件「Gate-S 用例」未交付（`cases/WP-S5_*.json` 为空）。作者在 `REPORT.md:98` 说明 `tools/gate_s/**` 属 gate-build 写范围——理由成立（该目录在 master 尚未入库），但按 §3「缺一即未完成」，需 gate-build 补案后才能对外称"完成"。另见 §④ I-7：Gate-S/deep_test 里 draft 模型的**历史体积是修复前的值**，gate-build 不能把历史值当真值，否则会把本修复误判成回归。
- **C2（治理证据）**：作者称 `brep.rs` / `exact_boolean.rs` 的写范围扩张获 Lead 2026-12-05 批准（`REPORT.md:66,71,74`），但**仓库内没有该批准的任何记录**。按 §5.1.1「不自行扩大 write scope」，需 Lead 确认该批准真实存在（本次派单给我的允许清单已包含这两个文件，故我按"已授权"审；仅记录证据缺失）。

---

## ② 逐条判据复跑结果表

环境照抄任务书：`PATH` 加 cargo、`TMP/TEMP=G:\newcad\target\tmp`、`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S5`、`OCCT_ROOT` 指向预编译树、`cargo -j 1`、输出重定向文件后读。
复跑 commit：`a8aea6de58d82e8341579614ab7cafcb16edb176`（= 作者报告 HEAD），工作树干净。

| # | 判据 | 作者声称 | 我的实测 | 命令 | 结论 |
|---|---|---|---|---|---|
| 1 | `draft_1p5_measured_1p5` 绿（壁角+体积双验） | 四壁 1.5°（±1.42e-14°）；388330.619041937，rel 0.0 | 四壁 `[1.5, 1.5, 1.5000000000000142, 1.5000000000000142]`；vol `388330.619041937`；rel `0.0` | `cargo test -j 1 -p aether-kernel --test wp_s5_draft_angle -- --nocapture` | **通过** |
| 2 | `draft_2_measured_2` 绿 | 四壁 2.0°；384488.897085696，rel 1.514e-16 | 四壁 `[1.9999999999999858, 1.9999999999999858, 2.0, 2.0]`；vol `384488.897085696`；rel `1.514e-16` | 同上 | **通过** |
| 3 | `draft=0` 路径保持（作者自加用例） | 400000 mm³，0° | `400000.000000000`，四壁 `[0,0,0,0]` | 同上 | **通过** |
| 4 | proven-red 真实（修复前红） | exit 101；实测 1.060781 / 1.414501 | 我回滚 hunk 后复现：exit **101**，`1.0607813409199167` / `1.4145007934175595` | 见 §③ D1 | **通过**（详见 §③） |
| 5 | `cargo test -j 1 -p aether-kernel` 全绿，"54 passed" 真实 | 51 → 54 passed | **54 passed, 0 failed**（逐测试二进制：4+3+0+2+13+12+9+3+5+3） | `cargo test -j 1 -p aether-kernel` | **通过** |
| 6 | 既有测试一个不少 | 原 51 个逐项仍在 | diff 无任何测试删除/改名/`#[ignore]`；基线 51 = 本分支 54 − 新增 3，且逐二进制计数与作者 `baseline_kernel_tests.txt` 完全一致（4+3+0+2+13+12+9+3+5） | 同上 + `git diff master...HEAD --name-status` | **通过** |
| 7 | `cargo test -j 1 -p aether-lang` 全绿 | 11 passed | **11 passed, 0 failed** | `cargo test -j 1 -p aether-lang` | **通过** |
| 8 | （作者未跑）occt-gated 既有用例 `draft_extrude_never_silently_loses_draft` | "未在本机执行" | **1 passed**：`drafted_volume=388330.619041937 closed_form=388330.619041937 fallbacks=[]` | `cargo test -j 1 -p aether-kernel --features occt --test auto_kernel draft_extrude_never_silently_loses_draft -- --nocapture` | **通过（我复核）**；作者 §5 隐患 1 关闭 |
| 9 | （Lead 门禁投影）`cargo fmt --all -- --check` | 未声称 | exit 0，零差异 | `cargo fmt --all -- --check` | **通过** |
| 10 | 评估器零改动 / 契约零改动 | 声称 | `git diff master...HEAD -- crates/aether-lang/src/evaluator.rs` 空；`aether-contracts` / `T15.0b_contract.md` 空 | 同上 | **通过** |

> 判据 5 的 "51→54" 我无法在**同一台机**上重跑基线（那需要另建 worktree + 全新 target 目录，且当时同机有其他 WP 在构建）。但等价证据充分：diff 只新增 1 个 3 用例测试文件、其余测试文件零增删 → 54−3=51，且分支上保留的 51 个用例逐二进制计数与作者基线日志一致。

---

## ③ 破坏性验证记录

做法：`git checkout master -- <file>` 把**指定 hunk 退回修复前**（该文件在本次 diff 里只有这一个 hunk），跑 `wp_s5_draft_angle`，再 `git checkout HEAD -- <file>` 恢复。每一步都记录了文件内的 helper 标记数（0=已回滚，1=已恢复）。

| 步骤 | 回滚哪个 hunk | 命令 | 结果 | 关键输出 |
|---|---|---|---|---|
| **D1** | 仅 `brep.rs`（视觉 B-Rep 顶点内缩循环，master 原式 `top = p - bis*draft_offset`） | `cargo test -j 1 -p aether-kernel --test wp_s5_draft_angle -- --nocapture` | **exit 101，2 failed / 1 passed** ✅ 变红 | 1.5°：四壁 `1.0607813409199167`，vol `391724.832653100`，rel `8.741e-3`；2.0°：四壁 `1.4145007934175595`，vol `388989.900868151`，rel `1.171e-2`；`draft_zero` 仍 ok；panic 于 `wp_s5_draft_angle.rs:104` |
| **D2** | 仅 `exact_boolean.rs`（exact B-Rep 副本） | 同上 | **exit 0，3 passed** ⚠️ 仍绿 | 3 条用例全绿、数值不变 → 该 hunk **无任何运行时测试覆盖**（见 §④ I-2，非阻塞） |
| **D3** | 两处一起回滚 | 同上 | **exit 101，2 failed** ✅ 变红 | 同 D1 数值 |
| **D4** | 恢复两处 | 同上 | **exit 0，3 passed** ✅ 恢复绿 | — |
| **FINAL** | 逐字节恢复后再跑一次 | 同上 | **exit 0，3 passed** ✅ | 最终状态复跑 |

**D1 的输出与作者 `proven_red_output.txt` 逐位一致**（1.0607813409199167 / 1.4145007934175595 / 391724.832653100 / 388989.900868151 / rel 8.741e-3 / 1.171e-2），即作者声称的 proven-red 是真的、可复现的。

**恢复与工作树状态**

- 审计前记录 sha256，恢复后核对：`brep.rs` `96f8e8c1…`、`exact_features.rs` `b3c99706…` 与审计前完全一致；`exact_boolean.rs` 内容与 `HEAD` blob（`4d7c1765…`）一致（`git hash-object` == `git rev-parse HEAD:…`），`git status --porcelain` 为空、`git diff` 为空、HEAD 仍是 `a8aea6d`。
- 说明：作者工具写出的 `exact_boolean.rs` 原为 LF，`git checkout` 恢复后是 git 的规范 CRLF（本仓库 `core.autocrlf=true`，提交内容不变，仅工作树行尾形式规范化）。这不影响任何判据，也不是缺陷。
- 未提交、未改测试、未改任何其它文件。

---

## ④ 问题清单（按严重度）

| # | 严重度 | 问题 | 位置 | 影响 / 建议 |
|---|---|---|---|---|
| I-1 | **中**（交付物，非代码） | Gate-S 用例（V3 §3 第 4 件）缺失，本 WP 无法用 Gate-S 机器复跑 | `docs/evidence/waves/WP-S5/REPORT.md:98` | 作者理由成立（`tools/gate_s/**` 属 gate-build，master 里 `tools/`、`cases/` 目前都不存在）。条件 C1：由 gate-build 补 `cases/WP-S5_*.json`（建议断言 `angle(draft extrude)=请求角±0.01°`；`volume=H(WD−(W+D)d+4d²/3)`，d=H·tanα，rel<1e-9） |
| I-2 | **中**（覆盖缺口，非阻塞） | exact B-Rep 副本的修复**没有任何运行时测试覆盖**：只回滚 `exact_boolean.rs` 时 3 条用量角/体积的用例仍然全绿（D2 实证） | `crates/aether-kernel/src/exact_boolean.rs:3167` | 该 hunk 与 `brep.rs:1683` 调用**同一个 helper、同一个 `draft_offset`**（静态等价），且 exact 副本影响 exact boolean / STEP 一致性，改它是必要的。但缺一条"exact 与视觉 B-Rep 的 draft 顶面顶点一致"的用例；建议后续补（不属 §4.2 判据，不阻塞） |
| I-3 | **中低**（风险，已披露） | 面法向内缩的顶点位移量为 `offset / sin(θ/2)`（θ=内角）：90° 为 √2·offset，10° 尖角为 11.5·offset；旧实现恒为 `offset`。因此**尖角/非凸多边形**顶面自交的 draft 阈值比旧实现更早（约 `sin(θ/2)` 倍），且无防护 | `crates/aether-kernel/src/exact_features.rs:54`；作者已在 `REPORT.md:96` 披露 | 凹角方向本身是对的（L 形凹角实测顶点应移到两条内偏线交点 `(100−d, 40−d)`，见 §附录A），不是新 bug；但"返回 Ok + 自交几何"这一既有静默降级类风险被放大。A01 验收只覆盖矩形/凸角（`REPORT.md:96` 已声明属后续能力）。建议 Lead 记入后续 WP（A 类信任项），不阻塞本 WP |
| I-4 | 低（证据） | "Lead 2026-12-05 裁决批准扩 scope" 在仓库内无任何记录 | `REPORT.md:66,71,74` | 本次派单允许清单已含 `brep.rs` / `exact_boolean.rs` 的 draft hunk，故按已授权审；仅记证据缺失（条件 C2） |
| I-5 | 低（证据卫生） | 作者 `proven_red_output.txt` 的 panic 行号是 `wp_s5_draft_angle.rs:94:9`，而 HEAD 测试文件的断言行是 `:104:9` → 该日志产自测试文件的较早版本（数值/消息与 HEAD 完全一致，我用 HEAD 文件回滚 hunk **复现了同样的失败与同样的数值**） | `docs/evidence/waves/WP-S5/proven_red_output.txt:12,17` vs `crates/aether-kernel/tests/wp_s5_draft_angle.rs:104` | 不影响结论（proven-red 真实且可复现），但严格说该证据不是 HEAD 的逐字节产物 |
| I-6 | 低（表述） | `REPORT.md:11` 写"`offset == 0` 时原样返回 `p`（位级不变）"——这点在代码上成立，但新测试 `draft_zero_keeps_the_straight_prism` 断言的是体积/角度，**不是位级**；"位级"结论来自读代码而非测试 | `REPORT.md:11`、`exact_features.rs:35-37`、`wp_s5_draft_angle.rs:130-164` | 表述可更严谨；不影响判据 |
| I-7 | 低（跨 WP 协调，非本分支缺陷） | `docs/evidence/deep_test/matrix.json` 里带 draft 的模型（`s03_cast`、`s03b_cast_nofillet`、`probe_draft`）记录的体积/质心是**修复前几何**的值；若 gate-build 以这些历史值为真值生成断言，本修复会让它们"变红"并被误判为回归 | `docs/evidence/deep_test/matrix.json:494,589`；`docs/challenge_exam/models/probe_draft.aether:1-2` | 非测试、仅历史证据；建议 gate-build 对 draft 相关行**重录**而非当作回归 |

> 关于"放宽断言/删测试/ignore"：**没有**。既有测试只有 1 处期望值改动（`auto_kernel.rs:531`，见 §附录A 证明其物理正确且是修复的必然结果），容差 `1e-9` 未动（该行不在 diff 里）；新测试容差 0.01°（缺陷量级 0.44°/0.59°）与 1e-9 体积容差都在 `wp_s5_draft_angle.rs:28,30` 明确写死并有注释说明；无 `#[ignore]`、无删除、无 `#[cfg]` 跳过新测试。

---

## ⑤ 我无法验证的地方（不猜）

1. **`cargo clippy -j 2 --workspace --all-targets -- -D warnings`**：未跑（Lead 门禁职责，需全 workspace 构建；当时同机已有其它 WP 在构建）。仅 `cargo fmt --all -- --check` 我跑了，exit 0。
2. **默认全量 workspace 测试（V3 §8 的 241 基线）**：未跑，只跑了 `-p aether-kernel`（54）与 `-p aether-lang`（11）。风险低但不为零：我检索了全仓 `draft≠0` 的 `extrude_polygon` 调用，非测试代码里只有 `evaluator.rs:563`（DSL 透传）与内核测试；`aether-app` 三个模型里的 "draft" 是 `hlr_drafting`（工程图），`dfm.rs` 只读面法向 → 但没有实跑 `aether-app/-assembly/-mcp` 的既有测试。
3. **occt 全量套件（188 基线）**：未跑。我只跑了 1 条 gated 用例（`draft_extrude_never_silently_loses_draft`，通过）。Lead 的 occt 门禁仍需跑全量。
4. **非凸/凹/尖角 draft 的实际几何**：**未验证**（全仓无此类用例）。§附录A 的凹角结论是数学推导，不是实测。
5. **Gate-S fast**：未跑（`tools/gate_s/` 在 master 未入库，本分支也没有）。
6. **"Lead 批准扩 scope"**：未验证（仓库内无记录）。
7. **与 WP-S3 / WP-S6 的合并冲突**：仅静态看 hunk 位置不重叠（`brep.rs` 的 draft hunk 在 1676–1690，WP-S3 的凸性判据在 `brep.rs:845` 附近），**未实测合并**。
8. **负 draft / 负 distance**：未被本次修改影响，但也没有测试；未验证。

---

## 附录A：数值独立复算（不许信作者公式，我另算了一遍）

几何：底 `100×80`，高 `H=50`，每条侧面按面法向内缩 `d = H·tanα`，顶面 `(100−2d)×(80−2d)`。

1. **闭式解**：`s = z/H` 处截面是 `(100−2ds)×(80−2ds)`（4 个侧面均为平面，`x = 100−ds` 等），故
   `V = H∫₀¹(100−2ds)(80−2ds)ds = H(8000 − 180d + 4d²/3)` —— 与测试 `wp_s5_draft_angle.rs:38-41` 一致。
2. **我不采信公式，直接按多面体做四面体分解（divergence theorem）复算**（python，独立实现）：

   | α | `d=H·tanα` | 多面体分解体积 | 闭式解 | 相对差 |
   |---|---|---|---|---|
   | 1.5° | 1.309296078 | **388330.61904193717** | 388330.61904193717 | 0.0 |
   | 2.0° | 1.746038475 | **384488.8970856962** | 384488.89708569617 | 1.5e-16 |
   | 0° | 0 | 400000.00000000006 | 400000.0 | 1.5e-16 |

3. **旧几何对照**（顶点沿两轴各内缩 `d/√2`）：多面体体积 = **391724.8326530996**，与作者"修复前实测 391724.832653100"及 `auto_kernel.rs` 原期望值一致（rel 1.0e-15）→ **旧的 occt-gated 用例在基线上确实是绿的，因为它断言的是缺陷值**；新期望 `388330.619041937` 与旧期望相差 8.7e-3 ≫ 1e-9 → **改期望值是修复的必然结果，不是"把红改绿"**。
4. 旁证：如果用"相似截面棱台"公式 `H/3(A0+A1+√(A0A1))` 会得到 388329.883（差 1.9e-6）——本几何截面**不相似**，测试没有误用该公式（这是它做对的地方）。
5. **角度恒等式**：侧面法向 `(0,−H,d)/√(H²+d²)`，与底面法向 `(0,0,−1)` 夹角 `= 90° + atan(d/H)`，`d=H·tanα` ⇒ 实测 `= α`。旧实现每条面只内缩 `d/√2` ⇒ 实测 `atan(tanα/√2)`，与 `proven_red` 实测 1.060781° / 1.414501° 完全吻合（可手算验证）。

## 附录B：根因是否命中 / 修复是否真按面法向（代码位置）

| 角色 | 位置（本分支 HEAD） | 说明 |
|---|---|---|
| 缺陷（master 原式） | `brep.rs` 1683-1688（修复前） | `bis = normalize(out1)+normalize(out2)`；`top = p − bis·draft_offset` |
| 缺陷副本（master 原式） | `exact_boolean.rs` 3169-3175（修复前） | 同一份角平分线位移的 exact 副本 |
| `draft_offset` 定义 | `brep.rs:1670`、`exact_boolean.rs:3160` | `distance * tan(draft_deg)`；⇒ 实测角 = `atan(offset/distance)` |
| 新 helper | `exact_features.rs:34-55` | 解 `n·out1 = n·out2 = 1`（Cramer 法则，行 46-53），顶点 = `p − offset·n` ⇒ 每条相邻面精确内缩 `offset` |
| 两处调用 | `brep.rs:1683`、`exact_boolean.rs:3167` | **两处都改了**，且共用同一 helper、同一 `draft_offset` |
| `draft=0` 保持 | `exact_features.rs:35-37` | `offset == 0.0` 早退返回 `p`（位级） |
| 角度测量是"真测" | `brep.rs:734`（`normal_acc += cross`，由实际三角顶点叉积）+ `brep.rs:764-765`（归一化）→ `to_face_metadata`(`brep.rs:2093`)，`normal` 来自几何，不是把 `draft_deg` 存回去 | 测试不是自证循环：回滚 hunk 就变红（D1）即证明 |
| 体积是"真算" | `brep.rs:881` `compute_mass_properties(&vertices, &faces)`（散度定理） | 同上，非闭式解回填 |
| 评估器无需改 | `evaluator.rs:553-563` | 只把 `draft` 标量透传给 `kernel.extrude_polygon`，零改动（diff 为空） |
| "两后端"真相 | `aether-kernel-occt/src/lib.rs:321-331`、`404-412` | OCCT 后端的 `extrude_polygon` 一律返回 `Err`（契约 D8/D16 #3#4），**不存在第三份 draft 实现**；`AutoKernel::extrude_polygon`（`auto_kernel.rs:453-484`）无论 feature 一律走 analytic ⇒ occt 构建下测的仍是这条 analytic 路径。所以"两后端"= 默认构建 + occt-feature 构建，两者我都验证通过（②第 5/8 行） |

## 附录C：既有测试期望值改动（唯一一处）的物理判定

- 文件行：`crates/aether-kernel/tests/auto_kernel.rs:531`，`inset = 50·tan(1.5°)/√2` → `50·tan(1.5°)`，闭式公式结构不变。
- **物理正确**：改后值 = 388330.619041937，我按多面体独立复算 = 388330.61904193717（rel 0）；改前的值 = 391724.8326530996，恰好等于旧几何的体积（rel 1.0e-15）。
- **不是为了让测试变绿**：这条用例在基线上本来就是**绿**的（它在断言缺陷值）；修复后不改它才会红（相差 8.7e-3 ≫ 1e-9）。因此改期望值是修复的必要配套，且 `assert_rel(..., 1e-9)` 容差未动。
- 该用例 `#![cfg(feature = "occt")]`，作者未本地跑；**我跑了**（②第 8 行）：1 passed，`drafted_volume == closed_form == 388330.619041937`，`fallbacks=[]`。

## 附录D：本次复跑的命令与原始输出位置（本机，非仓库内）

目录 `G:/newcad/target/tmp/rev-s5/`：`A_draft.log`（判据 1-3）、`B_kernel.log`（54）、`C_lang.log`（11）、`D1_red_brep.log` / `D2_exactonly_reverted.log` / `D3_both_red.log` / `D4_restored_green.log`（破坏性）、`FINAL_green_after_restore.log`、`OCCT_gated_test.log`（occt 复核）、`fmt_check.log`、`env.txt`、`D_result.txt`、`pre_hashes.txt` / `post_hashes.txt`。

```
cargo test -j 1 -p aether-kernel --test wp_s5_draft_angle -- --nocapture      # exit 0, 3 passed
cargo test -j 1 -p aether-kernel                                              # exit 0, 54 passed
cargo test -j 1 -p aether-lang                                                # exit 0, 11 passed
cargo fmt --all -- --check                                                    # exit 0
cargo test -j 1 -p aether-kernel --features occt --test auto_kernel \
        draft_extrude_never_silently_loses_draft -- --nocapture               # exit 0, 1 passed
```

> occt 复核说明：任务书给的 `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S5` 里没有 cadrum 缓存，若在该目录构建需从零编译 cadrum。为省时我改用 `CARGO_TARGET_DIR=G:/newcad/target`（复用已缓存的 cadrum 0.9.2 + aether-kernel-occt），从 WP-S5 工作树的源码编译（日志中 `Compiling aether-kernel … (G:\newcad\.worktrees\WP-S5\…)`，1m24s）。只写构建产物，不涉及源码；master 下次构建会按源码指纹自行重编。
