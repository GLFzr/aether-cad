# WP-S13 独立审查（rev-13，无项目历史记忆）

- 审查对象：`task/WP-S13`（worktree `G:/newcad/.worktrees/WP-S13`，HEAD `756dc0a`，merge-base `5a64300`）
- 审查期间 master 发生推进：开始 `78b17e3` → 结束 `8fffb25`（2026-12-06 02:19，含 WP-K3/WP-S10/WP-S6/WP0.3 + gate-s 返工）；本报告的“当前 master”指 `8fffb25`
- 方式：只读审计 + 临时改坏后 `git` 还原（未提交）。结束时工作树 `git status` 干净，唯一新增文件是本 REVIEW.md（未提交）

## ① 判定：**有条件可信**（合并前须关闭 2 个阻塞项；3 个重要问题建议同批修）

WP-S13 的核心交付是**真的**：`tools/docs_gate/` 从已提交的实测台账/JSON 取数（不是从文档读文档），改坏 AUTO 块/删块/坏标记都会 FAIL（已复跑）。7 条 §12b 勘误也确实落进了各自权威文件（含契约 v3.1 追加），契约 50 行纯插入、0 删除，未碰产品代码/实测 JSON。

但“判据通过”不可在 Lead 的主检出环境复现，且它报告的数字在合并瞬间已经过时：

1. **B1（阻塞，工具）**：本仓库 `core.autocrlf=true` 且没有 `.gitattributes`，**任何 fresh checkout/merge 写出的 `docs/CAPABILITY_SCOPE.md` 都是 CRLF**；此时 `check.py` 4/4 块全 FAIL，而 `gen.py` 又认为“无变化”，**无法自愈**。主树 `G:/newcad` 现在就是 CRLF（README 58/58 CRLF、CAPABILITY_SCOPE 130/130 CRLF），所有既有 worktree 亦然（抽查 WP-D1/WP-K3/WP-S10 的 PHASE15_HANDOVER 均 985/985 CRLF）。合并后 Lead 在主树跑 `python tools/docs_gate/check.py` 必然 exit 1，与“声称 exit 0”冲突。根因与修法见 ④-B1。
2. **B2（阻塞，数据源/时效）**：数字块绑定的是 **W1 台账 `b29d38f`** 的 260/194 与 **v1 Gate-S report**（lie 78/93），它们在**本分支自己的基线 `5a64300` 上就已经过时**（WP-S3 已并入基线，静态 +2/+3 → 约 262/197），在**当前 master `8fffb25` 上更过时**（自基线又新增 45 个 `#[test]`，静态粗算 default≈301 / occt≈223；且 gate-s 已按 D-013 返工冻结 v2：fast 141 例 lie 60 / full 168 例 lie 74）。工具硬编码 W1/v1 路径、无“证据过期”检测，**运行时 PASS 但不符合当前实测**——这正是 D03 要消灭的“自述数字与代码脱节”。合并前需 Lead 指定数据源（本 WP 内改读最新台账/v2，或书面接受 W1/v1 快照并在 `LEAD_DECISIONS` 记录），否则 D02/D03 不能收口。

建议同批修（不单独阻塞）：M1（D02 机器判据只查 `"D17"`，v3.1 第 395 行对它的描述不实）、M2（“禁止手写数字”未全量落地：块外手写数字实测不被抓）、M3（未接入 CI/Lead 门禁，V3 的“CI 自动生成”名不副实）。其余为文案/低危项。

## ② 判据复跑结果

工作在 `G:/newcad/.worktrees/WP-S13`（LF 工作树状态；下表“恢复后”均经 `git` 还原并验证干净）：

| # | 判据 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | 门禁必须 PASS | `python tools/docs_gate/check.py` | 5/5 数字块一致、repo_check 2/2、禁用旧自述 8/8，`exit 0`；打印的实测摘要 = W0 241/188、W1 260/194、三个 Gate-S JSON 的 pass/refused/lie/S/unknown/ratio | **通过（仅 LF 工作树）** |
| 2 | 故意改坏一个数字 → 必须 FAIL → 恢复 | README `260→262`（AUTO 块内）；CAPABILITY_SCOPE `pass 49→50` | 均 `exit 1`，FAIL 精确指向 `AUTO:test-counts-inline @ README.md` / `AUTO:gate-s-baseline @ docs/CAPABILITY_SCOPE.md`，并打印期望/现状；恢复后 `exit 0` | **通过** |
| 3 | 删掉必需数字块 → 必须 FAIL | 删除 README 的 `AUTO:test-counts-inline` 整块 | `exit 1`：`缺少 test-counts-inline`（`必需数字块 @ README.md`） | **通过（没有“块缺失默认通过”）** |
| 4 | 手写数字（块外）→ 是否也抓 | README 末尾追加一行“默认构建 **270** / OCCT 构建 **210**” | `exit 0`（PASS，未被抓） | **未覆盖（见 M2）** |
| 5 | 负向对照可复跑 | `python tools/docs_gate/selftest.py` | `RESULT: PASS — 全部负向对照均被门禁捕获（6 项）`，exit 0（基线/改数字/删块/坏标记/未注册块/重复块/旧 `75 / 82` 回写） | **通过** |
| 6 | 生成器幂等 | `python tools/docs_gate/gen.py --dry-run` | `0 个文件将被更新` | **通过** |
| 7 | 声称的 PASS 在现场复现性 | `rm docs/CAPABILITY_SCOPE.md && git checkout -- docs/CAPABILITY_SCOPE.md`（= fresh checkout 字节）后 `check.py` | 文件 130/130 CRLF；`check.py` `exit 1`，4 个 AUTO 块全 FAIL；FAIL 明细只有“内容与实测渲染不一致:”后**空行**；`gen.py --dry-run` 仍报“无变化” | **不通过（B1）** |
| 8 | 契约只增不改 | `git diff master...HEAD --numstat -- docs/evidence/T15.0b_contract.md`；`-U0` 看 hunk | `50 0`（50 插入 0 删除）；仅 2 个纯插入 hunk：头部 `+8` 一行版本说明、`+391` 起新增 `## Contract v3.1`；D1–D16 与 v3 正文 0 改动 | **通过** |
| 9 | 未触碰产品代码/实测 JSON | `git diff master...HEAD --name-only -- crates apps Cargo.* tools/gate_s docs/evidence/gate_s docs/evidence/waves/W0 docs/evidence/waves/W1 docs/evidence/plan_audit` | 0 个文件（全部改动 = 6 个既有文档 + `tools/docs_gate/**` + `docs/evidence/waves/WP-S13/**`）；无文件删除/重命名 | **通过** |
| 10 | 证据快照可复核 | 校验 `docs_gate_facts.json` 里 10 个 sources 的 sha256/bytes | 10/10 与磁盘一致；`ok=true, checks=17`；acceptance.log 与一次重放输出一致 | **通过** |
| 11 | 7 条勘误逐条核对 | 见 ③ 表 | 7/7 落到权威文件正文（#1/#6/#7 为契约 v3.1 的 supersede 段，#2–#5 为原地修订） | **通过（个别措辞见 M7/M8）** |

## ③ 7 条 §12b 勘误逐条核对

对照 `docs/PHASE15_HANDOVER.md:941-951`（§12b 原表）与改后权威文件；行号均为改后工作树行号。

| # | 落点（REPORT 声称 → 核实） | 正文真的改了？ | 与代码/实测口径是否一致（文件:行号） | 结论 |
|---|---|---|---|---|
| 1 | contract:397（v3.1 D9.1）✅ | 是（契约新增 supersede 段；旧 D9.1 错行仍在 contract:142，靠头部 :8 与 v3.1 的 supersedes 句指向） | 解析后端 `crates/aether-kernel/src/brep.rs:2193-2202` 每边 7 个 float（起终点 + edge_id）；契约 mock `crates/aether-contracts/src/lib.rs:511` 7 元素；GUI `apps/workbench-ui/src/components/Viewport3D.tsx:213-220` 按 7 解析；OCCT 侧 `crates/aether-kernel-occt/src/mesh.rs:317-354` 重建 stride-7 且禁 NaN；钉住测试 `mesh_metadata.rs:153-215` 断言 `%7`/无 NaN/尾元素为稠密 id | **通过（不是 NaN 口径）** |
| 2 | PHASE15:345 + plan:352 ✅ | 是（两处原地改） | `longest_top_edge_id` 已不在当前树（仅历史文档提及）；数值自洽：100 边 100·(36−9π)=772.566，80 边 = 618.0533；历史实测值未复跑 | **通过（历史断言未复核）** |
| 3 | PHASE15:354 + plan:317 ✅ | 是（两处原地改） | `WithinSphere` 对边用中点：`crates/aether-kernel/src/selector.rs:161-164`、`crates/aether-kernel-occt/src/selector.rs:22,385`；4 条 Y 向边中点距 `[0,40,50]` = 0/50/100/111.8 → r=10 恰 1 条；旧 `[50,40,50],r=60` 两条 50≤60 → 2 条，与 §12b 一致（按代码语义推算，未运行测试） | **通过** |
| 4 | survey:692（配方）✅ | 是（原地改） | `crates/aether-kernel-occt/src/selector.rs:1060-1104`：`d=normalize(n1−n2)`，双探针 `m±εd`，双双 false=Convex、双双 true=Concave、不一致=`measured=None`→Err；与 survey 新配方一致 | **通过**（但 survey:710 残留一行错误阈值，见 M8） |
| 5 | plan:437 ✅ | 是（原地改） | 解析后端 `brep.rs:851-866` 外二面角 `180±bend`、Convex=>180.5；WP-S3 的 `crates/aether-kernel/tests/wp_s3_convexity.rs:120-162` 与 OCCT 侧 `mesh_metadata.rs:424-433` 都断言盒棱/孔缘 = **270°** ⇒ 与 WP-S3 新口径一致；不是 90° | **通过** |
| 6 | contract:427（v3.1 D15.5/D4.4）✅ | 是（契约新增澄清段；D15.5 原文 contract:216-249，D4 事实段 contract:76-83 未改） | 公开 API 空选择器 Err：`crates/aether-kernel-occt/tests/fatal_defects.rs:434-470`（fillet/chamfer/shell 三方法）；内部 `shell_core` 64384/-30：`crates/aether-kernel-occt/src/features.rs:474-515`；钉住测试名均在 W0/W1 台账中 | **通过**（“D4.4 要求 64384”措辞不精确，见 M8） |
| 7 | contract:411（v3.1 D7.5）+ survey:710 ✅ | 是（契约 supersede 段 + survey 原地改） | 1 邻面 → SmoothTangent：`crates/aether-kernel/src/brep.rs:826-833`（`distinct_faces.len()==1`，180°/SmoothTangent）、`crates/aether-kernel-occt/src/selector.rs:503-519`（<2 邻面→SmoothTangent，≥3→Err）；回归 `crates/aether-kernel-occt/tests/selector.rs:803 seam_edges_are_smooth_not_an_error`；错误 `Err` 会让含缝边体整查询失败，与 §12b 一致 | **通过** |

附：§12b 表头“6 处错误→7 处”被修正（handover:943），新增“落正文（WP-S13）”第 6 列，7 行落点全部与 ③ 表一致；7 条钉住测试名（`mesh_maps_…`、`export_snapshot_works_for_an_occt_solid`、`seam_edges_are_smooth_not_an_error`、`features::tests::sealed_box_shell_*`、`empty_selector_is_an_error_not_a_silent_success`、`face_and_edge_metadata_are_populated`）逐个在 W0/W1 四份台账中存在。

## ④ 问题清单（按严重度；文件:行号）

### 阻塞项

**B1｜CRLF 工作树下 `check.py` 永远 FAIL，`gen.py` 修不了，主检出环境不可复现“exit 0”**
- 证据：`core.autocrlf=true`（`C:/Program Files/Git/etc/gitconfig`），仓库无 `.gitattributes`（`git check-attr text eol` = unspecified）。fresh materialize `docs/CAPABILITY_SCOPE.md` → `CRLF=130`；`python tools/docs_gate/check.py` → `exit 1`，4 个块 FAIL，明细为空行；`gen.py --dry-run` → “无变化”。
- 根因：`tools/docs_gate/blocks.py:184-203` 的 `apply_rendered` 按**文件自身**换行风格生成（CRLF 文件写 CRLF 块），而 `blocks.py:233-239` 的 `compare_block`/`blocks.py:242-253` 的 `diff_text` 用 LF 渲染文本逐字比对；两边永不相等，且 `diff_text` 按 `splitlines()` 比较会把“仅换行不同”渲染成空 diff，极难排查。`gen.py` 因此也无法收敛。
- 影响：merge 到主树后（merge/checkout 都会按 autocrlf 写 CRLF），Lead 复跑判据必 FAIL；当前主树 `README.md` 58/58 CRLF、`docs/CAPABILITY_SCOPE.md` 130/130 CRLF，全部 worktree 同样 CRLF。
- 建议修法（任选/组合）：`compare_block` 两侧先 `replace("\r\n","\n")` 再比（并让 `diff_text` 对“只剩换行差异”给出明确提示）；或加 `.gitattributes`（`README.md`、`docs/**/*.md` 用 `eol=lf`）并 renormalize；`acceptance.sh:5` 改 `set -eu` 并汇总各步 exit。

**B2｜数字/证据源已过时：本分支基线 262/197、当前 master 约 301/223；Gate-S 已冻结 v2（lie 60/74），文档仍把 v1（lie 78/93）标为“验收基线”**
- 时间线：W1 台账在 `b29d38f`；WP-S3 合并（`29ec799`/`5e3d3e7`）在**本分支基线 `5a64300` 之内** → 基线静态约 default 262 / occt 197（WP-S3 新增 2 个 default-visible、3 个 occt-visible `#[test]`；`docs/evidence/waves/WP-S3/REPORT.md:69` 自证 workspace 243=241+2）。
- 当前 master `8fffb25`：自 `5a64300` 再新增 45 个 `#[test]`/`#[tokio::test]`（`git diff 5a64300..master`，无删除；WP-K3 20、WP-S6 11、WP-S10 9、WP0.3 3、gate-s/wire 2）→ 静态粗算 default≈301 / occt≈223。
- Gate-S：`docs/evidence/gate_s/FREEZE.md:1-14` 已冻结 v2；`report_baseline_v2.json` = 141 例 lie 60，`report_full_v2.json` = 168 例 lie 74（`LEAD_DECISIONS.md:56-61` D-013 要求以此结算）。WP 的 `docs/CAPABILITY_SCOPE.md:47-69` 仍把 v1 的 138 例/lie 78/93 写成“Gate-S 验收基线”。
- 工具侧：`tools/docs_gate/evidence.py:31-39` 硬编码 `docs/evidence/waves/W1/*` 与 `docs/evidence/gate_s/report_{baseline,full}.json`，`check.py` 无“证据比 HEAD 旧/存在更新 wave 或 v2 报告”的检测 ⇒ 运行时 PASS 但数字与当前实测不符。`REPORT.md:108` 自己也承认“当前 HEAD 套件数大于该值”，但把原因写成“master 之后又合并了 WP-S3”（WP-S3 其实已在分支基线内，低估了过时量）。
- 建议：由 Lead 指定数据源——要么本 WP 内改为选“最新 wave 台账 + 最新 Gate-S 报告（v2）”，并在合并后重跑 `gen.py`；要么在 `LEAD_DECISIONS` 明确接受“W1/v1 快照”并改掉“验收基线”这个措辞。仅靠块内写 `W1 台账 b29d38f` 不足以支撑“自述数字与实测一致”。

### 重要（建议同批修，不单独阻塞）

**M1｜D02 的机器判据名不副实，v3.1 对 Gate-S 用例的描述不实**
- `tools/gate_s/cases/c_honesty.json` 的 `C-AUDIT-D02-errata` 只做 `contains: "D17"`（WP0.1 起就恒真）；`tools/docs_gate/check.py:128-137` 镜像同一条。7 条勘误没有任何自动回归护栏，D02 收口全靠人工表。
- `docs/evidence/T15.0b_contract.md:395` 写“`C-AUDIT-D02-errata`（要求本文件含本段勘误内容…）”——**不实**，该用例只要求 `"D17"`。这句话本身是权威契约里的错误陈述，应改。建议同时把用例升级为对 v3.1 关键句（stride-7 / SmoothTangent / D15.5 优先级）的 `contains`。

**M2｜“禁止手写数字”没有全量落地（实测可绕过）**
- 实测：README 追加一行手写“270 / 210”后 `check.py exit 0`。门禁只覆盖 `DOC_FILES = README.md + docs/CAPABILITY_SCOPE.md`（`blocks.py:25`）里的 5 个 AUTO 块 + 8 条 `BANNED_LITERALS`（`blocks.py:32-45`）。
- `docs/CAPABILITY_SCOPE.md:36` 的“文中未标记的旧自述数字**一律**视为不可核实，由校验器禁用”属过度声明；README:17-20 仍有 82、7 of 82、2.57 %、0.1 µm 等手写自述数字（`all 82 parts`、`7 of the 82…`、`2.57 %`）。
- 建议：对这两个文件做“块外数字白名单/扫描”（例如只允许日期、章节号、WP 编号），或至少把 README 里带统计含义的数字也纳入台账。

**M3｜未接入 CI / Lead 门禁，“CI 自动生成”名不副实**
- `docs/NEXT_ROUND_PLAN_V3.md:121` 动作写“自述数字 **CI 自动生成**（禁止手写数字）”；实际 `.github/workflows/ci.yml`（全文）与 `tools/lead_gate/gates.sh`（全文）都没有 `docs_gate`，只有人工 `tools/docs_gate/acceptance.sh`。本次 master 漂移已证明数字会静默过期；建议在 `ci.yml` 与 `gates.sh` 各加一行 `python tools/docs_gate/check.py`（作为硬门）。

**M4｜证据“被测源码 commit”把 dirty 运行渲染成干净 commit**
- `tools/docs_gate/evidence.py:166-168` 用 `tested_source_commit or repo_head` 取 commit，未看 `repo_dirty`；`blocks.py:104-105` 直接输出“被测源码 `{commit}`”。
- 事实：`report_baseline.json`（fast）`repo_dirty=true`；`docs/evidence/waves/W1/gate_s.json` `tested_source_commit=null, repo_dirty=true` → 文档却写“被测源码 `0f8e5cc` / `bd767e2`”。与 D03 的“诚实”主题冲突，建议 dirty 时渲染 `commit+未提交改动` 或直接省略 commit。

### 次要（低危）

- **M5** `tools/docs_gate/evidence.py:247`：“W1 测试名缺失”交叉核对把 **0** 硬编码为期望值，而不是 `len(missing_default)`；台账写 0、实测缺失>0 时漏报（块虽会渲染真实值，但交叉核对失效）。
- **M6** `docs/evidence/T15.0b_contract.md:427-441` 把“D4 第 4 条要求承认封闭盒 −2 是 Ok(64384)”作为冲突一方；实际 64384 在 D4 的**事实段**（contract:76-83），D4.4 说的是“失败判据是塌陷/自交，不是有没有 open face”。澄清结论不受影响，措辞应精确。
- **M7** `docs/evidence/T15.0b_contract.md:417-425` 的 D7.5 决策表只列 0/1/2 邻面，漏“≥3 邻面 → Err”；代码（`crates/aether-kernel-occt/src/selector.rs:503-519`）对 0 与 ≥3 都 Err。
- **M8** `docs/evidence/plan_review/CADRUM_API_SURVEY.md:710`（勘误 #4 修正配方的同一 bullet）仍写“`n1`/`n2` 退化（`length < 0.5`，两法向抵消，即 180° 平面）→ `SmoothTangent`”：与代码 `is_smooth`（`selector.rs:164,981-983`：`|n1−n2|≤1e-9` 或 `n1·n2>1−1e-9`，即法向**相同**为平面）不符；单位法向也不存在 `length<0.5`，“抵消”应为“相同”。属沿袭原文的残留错误，既然该段落已重写，应一并修正。
- **M9** `docs/evidence/T15.0b_contract.md:402-403` 说“OCCT 的 `Mesh.edges` 是 NaN 分隔折线，桥接时必须**转换**成 stride-7”——实现是从 `iter_edge()` **重建**（`crates/aether-kernel-occt/src/mesh.rs:317-354`），不是转换 `Mesh.edges`；结果相同但措辞不准。
- **M10** README 删除内容：`git diff` 显示 3 行删除含“7,352 PCURVE / 3,437 SURFACE_CURVE / 239 SEAM_CURVE”和“58 frontend / 51 Python”，改由新的表示诚实说明替代。REPORT 的理由是“过期且不可核实”，但若这些曾是有效实测，属信息丢失；建议 Lead 在合并说明里确认取舍（`blocks.py:32-45` 的 `BANNED_LITERALS` 决定了它们不得再出现）。
- **M11** `tools/docs_gate/acceptance.sh:5` 仅 `set -u`，不 `-e`/不汇总 exit；`:27` 把 `--json` 输出重定向到 `/dev/null`，该步失败不影响脚本退出；且证据日志第 3 行 `git rev-parse --short HEAD` = **`5a64300`**（提交前运行），日志没有记录所测工作树内容哈希（REPORT 未声明“证据对应 5a64300+未提交改动”）。
- **M12** `docs/evidence/plan_audit/register.json:1132-1146`（D02）与 `:1149-1166`（D03）仍 `status_now: open`；REPORT.md:109 已交底但 WP 未改（scope 允许 `docs/**` 但作者选择留给 Lead）。另 D03 还有工具名不副实等非数字项未动（REPORT §5.8 已声明），D03 不能整体置 fixed。
- **M13** W1 侧证 `docs/evidence/waves/W1/gates.summary` 自相矛盾（`TEST_OCCT=101`、`TESTNAME_MISSING_OCCT=188`，而 occt 台账 194/0）；`evidence.py:285-292` 仅 WARN 不阻断。可接受（以台账为准），但建议 Lead 重跑门禁时刷新该文件。

## ⑤ 未验证处（明确写“未验证”，不要当结论）

1. **未跑 cargo**：260/194、262/197、≈301/223 都是 `#[test]`/`#[tokio::test]` 静态计数与归属推算，**未**用 `cargo test -- --list` 实测；当前 master 的准确套件数未验证。
2. **未复跑 Gate-S**：只核对“报告 JSON ↔ 文档块”的数值一致性；v1/v2 仪器语义差异、lie 明细未复核。
3. ③ 表中钉住的测试仅确认“测试名存在于 W0/W1 台账”，**未**在当前 HEAD 跑绿；`capability_boundary_eval` 在 `--features occt` 下恢复通过也未复跑。
4. §12b 的历史断言未独立复核：`longest_top_edge_id` 取全局最长边（函数已不在树中，无法执行）、1439 角扫描、T4 选择器“实测 1 条”（本报告按代码语义推算 1 条，未运行）。
5. CRLF 影响基于 `git checkout`/merge 写入路径的实测与过滤器行为推断；**未执行 merge**（红线），未在合并后的主树实跑。
6. `register.json` 的 U+FFFD 编码损坏、`docs/evidence/waves/W1/gates.log` 未被提交（`.gitignore` 的 `*.log`）等旁支未核查。
