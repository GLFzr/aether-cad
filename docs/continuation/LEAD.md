# 多代理总控操作手册

本手册指导总控按可用席位调度 108 个实现模块和独立复核。以实际宿主容量为准。子代理不能自行扩队。

## 0　启动前确认真实位置

```powershell
Set-Location G:\newcad
git status --short --branch
git rev-parse HEAD
git worktree list --porcelain
git log -4 --oneline
git show -s --oneline 929b747
git branch --contains 929b747
Get-PSDrive G
Get-Command git, cargo, python, bash
python -X utf8 tools/continuation/plan.py check
python -X utf8 tools/continuation/plan.py next
python -X utf8 -m unittest discover -s tools/continuation -p 'test_*.py'
```

任何原生命令非零都要记录，在下一条命令覆盖退出码前检查 $LASTEXITCODE。next 显示「当前验收」表示本轮尚无完整凭据，先查看证据目录和已有树，不等于没人开工。hold、stop、finish 均停止新增实现派单。若基线已前进，对照 [旧交接](../PHASE18_25_PROGRESS_HANDOVER_20261214.md) 的未完项与实际 Git 差异后再取舍。既有工作树、未跟踪探针及用户在途改动保留。不要 reset、clean 或在原工作树套用旧清理命令。

首次实施，确认计划文件都已进入执行基线。若本次计划尚未提交，只在有本地实施授权且已核对变更归属时把 docs/continuation 与 tools/continuation 两目录作为单独本地提交，不夹带其他修改。已有暂存内容须隔离。总控在新工作树维护自己的集成分支；不在原 master 上执行合并。分支或路径存在时先核查并续接，不强制重建。

```powershell
$repo = (git rev-parse --show-toplevel).Trim()
$base = (git rev-parse HEAD).Trim()
$lead = Join-Path $repo '.worktrees/cont-lead'
git worktree add -b cont/integration $lead $base
if ($LASTEXITCODE -ne 0) { throw '检查既有集成树' }
Set-Location $lead
$env:OCCT_ROOT = Join-Path $repo 'target/occt-prebuilt/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
$env:RUST_TEST_THREADS = '1'
$bash = 'C:\Program Files\Git\bin\bash.exe'
Test-Path (Join-Path $env:OCCT_ROOT 'inc')
& $bash -lc 'command -v comm && command -v cargo && command -v python'
```

本机默认 bash 指向 Windows system32，旧脚本采用 Git Bash 路径。先核实实际工具链和 20 个库，缺少 OCCT 必须显式记录。新的 Git 工作树不会继承 exports/、target/ 或外部的测试包。旧包只读定位到原仓库 exports/mcp-benchmark-1224；FSEC 应在集成工作树独立重建，不在原交付目录写入。Git 工作树中的 .git 是文件。

## 1　按模块滚动派工，不等整轮收齐

### 总控先定边界

- [CORE](modules/CORE.md)、[PRODUCT](modules/PRODUCT.md)、[DELIVERY](modules/DELIVERY.md) 各有 36 个模块。每行是一份专属工作。WORK.md 中的 36 张父卡给出集成目标和业务验收，**实际写权限只取模块表对应行**。如 W00-A1 只维护 gates.sh，A2 维护 fsec_gate.sh，A3 负责独立沙盒测试。不能用父卡的大目录扩大许可。多路径之间以空格分隔。@evidence 表示仅交证据。
- 总控在阶段开始前冻结跨模块输入输出样例、单位、错误码、失败语义和数据版本。未依赖运行后端的任务可从样例开工，模拟输入要标出；退出本轮时必须用真实接口重跑。总控独占未分派的模块注册、依赖文件、路由和公共文档。若某入口已明确派给一名作者，总控另给它最小接线变更，不能并发改同一文件。
- 初始阶段可提前做 W00–04 的无依赖任务。W04、W07、W10 的 continue 分别开放 W05–07、W08–10、W11。各轮仍依序签收。**提前开发与提前合入分开管理**。W02 可能提前做清单校验，但 W00 的集成候选不可带入 W02 代码。只使用前置已签收提交，不能读取同伴尚在写的目录。W10 真机压测与 W11 最终复核盯住冻结的产品版本，新增证据提交不能暗改产品。
- 子代理人数取宿主真实可用并发上限，扣掉总控和无关会话。首次按 9 席方案规划；宿主只有 3 席就以 3 运行。每个模块独立指派。槽位紧张时可让同一执行者依次接不冲突的模块，每个模块仍独立提交、复核。不要让同一人在同轮既实现又复核。保留至少一个可轮换的纯复核角色，有积压就优先给复核任务；优先用没有作者上下文的新会话。无需常驻 108 个进程。
- 只有总控在 **集成树** 运行会更新调度状态的命令。active.json 位于 docs/evidence/continuation/，首次 claim 时才创建。它记录最近状态和操作历史，随每次交接独立备份或做仅证据提交。工具只读写台账，不会自行发起模型调用、创建 Git 树、提交或合并。不要从子工作树各建一份状态。

### 派工循环

以下 PowerShell 示例中的编号可替换。每一个写状态动作都要先看上一条的真实结果。$slots 是整个子代理池大小，工具会扣掉在岗者，不能再填剩余席位。

```powershell
$slots = 3  # 依宿主实际席位设置，充足时改为 9 或 12
$plan = 'tools/continuation/plan.py'
python -X utf8 $plan status --slots $slots
python -X utf8 $plan next --slots $slots
python -X utf8 $plan next --slots $slots --all
python -X utf8 $plan why W01-A3
```

1. **选工作。** next 优先补齐复核，再看本轮、能解锁多少后续工作和依赖深度。首批优先派基础设施、复现、试点三线。--all 展示候补池，不得把候补当同时在岗。必要时优先解决已阻塞合入的高成本问题。为每个空位取不同任务，派一份更新一次状态。不能让可运行的脚本和文档任务等一个耗时的 OCCT 任务。
2. **建隔离树。** 无前置任务从当前已验基线开树；有前置时在专属临时集成树按序合入显式需要的已审提交，保持祖先关系，用所得 SHA 作为 base，不要把早做的模块混入主集成树。先核对冲突，不能靠复制未提交文件代替依赖。claim 会逐个核查依赖提交是否在 base 历史中。

```powershell
$id = 'W00-A1'
$base = (git rev-parse HEAD).Trim() # 有依赖时换成已含所有前置的 SHA
$wt = Join-Path $repo ".worktrees/cont-$id"
git worktree add -b "cont/$id" $wt $base
if ($LASTEXITCODE -ne 0) { throw "先核查已有树 $id" }
python -X utf8 $plan dispatch $id --slots $slots
```

3. **派发。** 在支持子代理的宿主用 spawn_agent，任务名如 cont_w00_a1。将 dispatch 全文附在以下消息后，先替换实际值。「本次工作目录 <绝对路径>，分支 <分支>，起点 <完整提交>，独占资源窗口 <条件>。严格按模块交付，先核工作树，再交基线失败、实现、正反测试、提交和未知项。未分配资源时可先读代码或写隔离夹具。遇阻汇报文件和复现命令，不跨域修改。」取得真实 ID 后立刻 claim；若登记失败，先暂停刚派出的工作，核对重复派发和席位。用 send_message 通知窗口和接口变化。没有新会话时用 followup_task 给已空闲且角色兼容的代理下一张卡。不要绕过宿主额度。
4. **提交。** 作者将实现、自己的 REPORT.md 与 proven_red.json 一起提交，回报完整 SHA。总控用 git diff --name-status <base>..<sha> 再核对。submit 会校验提交存在、起点及路径，将工作移入待审并释放实现席。若超域，把公共注册单独交总控处理，不能直接放宽通配符。

```powershell
python -X utf8 $plan claim $id --agent $authorId --base $base --slots $slots
# 作者完成后
python -X utf8 $plan submit $id --sha $commitSha
python -X utf8 $plan next --slots $slots
python -X utf8 $plan review $id --slots $slots
```

5. **独立签收。** 用 git worktree add --detach <审查树绝对路径> <待审完整 SHA> 新开审查树指向待审提交，审查人不继承作者推理。用 review 提示词派发并执行 take。复核人先推导期待、重放基线与新行为、在临时副本破坏关键逻辑后验证测试变红，记录恢复情况。不得自己修实现。审查人把 REVIEW.md、replay.log 交给总控，审查报告须逐行写 reviewer=<准确代理 ID>、commit=<被审完整 SHA> 和 verdict=accepted 或 verdict=rework，替换尖括号和内容，每个字段只出现一次。退回或重开后同轮历史身份仍计入隔离检查。审查未完成或失败时用 block。总控只将四份原证据原样收进集成树对应目录供工具核对，先不合并未来业务代码。提前收进来的作者文件与后续合并须字节一致，防止 Git 未跟踪文件冲突。

```powershell
python -X utf8 $plan take $id --agent $reviewerId --slots $slots
# 总控验证四份材料并保存后
python -X utf8 $plan accept $id --sha $commitSha
python -X utf8 $plan next --slots $slots
```

6. **滚动补位。** 任一模块 accepted 后解锁依赖它的子包。卡内要求三个模块都通过后才跑父卡级黑盒测试；不等其他父卡。每轮九项签收后，总控按依赖排序在集成树合入已审分支，保留真实 commit 的祖先关系。集成前先提交仅证据的资料与状态，防止覆盖。用 git merge --no-ff --no-edit <提交号>。模块分支若已有前置合并，先检查它没有偷偷带入未经审查的业务。冲突或接口改义都要重审。完成公共接线、真实集成测试与第 3 节门禁。候选提交和随后证据提交分开。
7. **节流。** 不限制纯计算脚本、文案与模拟测试的并行数量，受总席位限制。一个 Windows 桌面同时只跑一个 CAD 操作会话；同一台机器同时只给一条 OCCT/长构建或正式计时通道。真实门禁时禁止别的构建和桌面操作；其余代理仍可只读审查、写未合入的测试。重型构建按树设独立 CARGO_TARGET_DIR，RUST_TEST_THREADS=1，cargo test -j 1。只给需要编译的树分配缓存，按历史每树 8–12 GB 留余量，先查可用空间。资源锁由总控在 BOARD.md 记录，slots 不代替硬件锁。

### 断点恢复与返工

```powershell
python -X utf8 $plan block W00-A1 --note '实现代理中断，已落盘文件见任务树，未提交'
python -X utf8 $plan retry W00-A1 --note '核对 diff 后交接，继续使用原树'
# 已提交的任务仅审查进程失败，先 block，retry 默认回到待审，保留被审提交
# 若被审实现需要返工，先 block 后使用下面一条
python -X utf8 $plan retry W00-A1 --rework --note '空测试表被误放行，基线已保存'
# 有签署的未封版模块发现新缺陷，先停关联在岗任务并标 blocked
python -X utf8 $plan reopen W00-A1 --note '复核时发现目标路径依赖，撤回受影响结果'
```

block 只释放调度席，不会中止进程。先确认宿主任务确已结束或停止。作者异常时保留原树，包括未跟踪文件；必要时仅对归属清楚的文件创建救援分支，标 unverified。已提交任务只丢审查人则重派复核，无须重做实现。reopen 撤销尚未封版的下游签署和分配，事件留在 active.json；重新派工前将旧证据按尝试号归档，更新依赖基线，保留分支与原件。已封版问题须另立回归与修复候选，不直接改旧凭据。额度用尽时记录真实恢复时间，先做总控自己的核查，不伪造并行或独立签名。两轮返工仍失败先拆到最小复现。


## 2　W00 特例与 W01 起点

旧三包已在 HEAD，不需要再次合并。W00 实现结束后安排三名不同于原作者的审查员逐包在新候选副本上审，编译窗口串行。按实际代码定位测试，以下命令从对应工作树执行。保存原始输出与 $LASTEXITCODE，禁止只截最后几行。

| 旧包 | 定向复核 | 单独证据 |
|---|---|---|
| WP-21.2 | cargo test -j 1 -p aether-kernel --test wp_21_2_drawing_symbols --test wp_21_2_tnp_dimensions --test wp_21_2_value_collision；另跑 cargo test -j 1 -p aether-mcp --test wp_i2_tolerance_pmi。量实际 DXF 和 datum A，核对测试污染 | legacy-21.2.md |
| WP-22.1 | cargo test -j 1 -p aether-kernel-occt --features occt --test wp_22_1_surfacing。核对 FFI 是否实际启用，区分截面测量与变半径规律的端部差 | legacy-22.1.md |
| WP-24.1 | cargo test -j 1 -p aether-fea。旧矩阵基线、热解与边界重绑独立复算，不能只看测试总数 | legacy-24.1.md |

无法通过则开补修小单并复审，或在独立候选从最近通过的 W3（349b830，核对旧门禁）恢复最小范围，保留原 HEAD 和未审功能并在三份记录注明未入候选。改候选基线就重建当前卡及审查、重测全部，勿修改历史。WP-19.1（929b747）保持隔离；除非真实复核流程需要实时会话，否则不合并。旧 OPEN-BEVEL、TESS、AAG、DSL、CAVITY 及过时 Gate-S 期望逐项转入 BOARD，先修会影响交付测量的，再处理其他问题。契约有意变化的旧期望必须用新旧可观测结果和独立审查更新，不可跳过。

W01-A 定向入口为 cargo test -j 1 -p aether-app --test wp_d1_mass_properties --test wp_k11_delivery_consistency，并用 --no-default-features 再跑。W05-A 另跑 cargo test -j 1 -p aether-mcp --test wp_i10_design_table。新名字先用 -- --list 核对匹配数，零匹配不算绿。涉及规范建模或真实交付时先读 .agents/skills/aether-cad-spec-modeling/SKILL.md，按范围保存逐件健康、视图、剖切、质量、回读及装配抽检，未覆盖项写入台账。

## 3　总控波尾门禁

旧版 gates.sh 硬编码 cd /g/newcad、目标目录和 OCCT_ROOT，旧 fsec_gate.sh 会取消目标目录，--full 会刷新文档。**W00-A 修复并在副本验证前，禁止在子树直接运行这组旧脚本作为基线。** 先在隔离树按脚本拆开逐条执行 cargo fmt、clippy、测试与 --list，保存起点，或在未改源码的独立树上仅应用已审门禁改动采集对照。Git Bash 与 PowerShell 路径不能混写。

W00-A 完成后，以下是要求兼容的调用。集成树使用自己的 target 和 target/analytic。若 W00 修改了调用形式，先同步此段和台账。每次重跑指定新的输出目录。所有退出码须逐次检查，复验窗口不允许其他代理编译。

```powershell
$ErrorActionPreference = 'Stop'
$env:RUST_TEST_THREADS = '1'
$env:CARGO_TARGET_DIR = Join-Path $lead 'target'
$candidate = (git rev-parse HEAD).Trim()
$run = "CONT-$wave-" + (Get-Date -Format 'yyyyMMdd-HHmmss')
$ev = Join-Path $lead "docs/evidence/continuation/$wave"
New-Item -ItemType Directory -Path $ev -Force | Out-Null
& $bash tools/lead_gate/gates.sh $run --with-gate-s
if ($LASTEXITCODE -ne 0) { throw '三构建或快测失败' }
& $bash tools/fsec_gate.sh --build --full *> "$ev/fsec.log"
if ($LASTEXITCODE -ne 0) { throw 'FSEC 失败' }
python tools/docs_gate/check.py *> "$ev/docs.log"
if ($LASTEXITCODE -ne 0) { throw '文档漂移' }
python tools/docs_gate/check_final_consistency.py *>> "$ev/docs.log"
if ($LASTEXITCODE -ne 0) { throw '历史口径不一致' }
if ($wave -eq 'W11') {
    python tools/gate_s/run.py --full --json "$ev/gate_s_full.json"
    if ($LASTEXITCODE -ne 0) { throw '全量失败' }
}
```

- 复制当前 run 的 gates.log、gates.summary、gate_s.json 到 $ev；先核对实际 HEAD 和二进制摘要。保留三份原始列表与日志，剔除个人敏感路径时记录脱敏方法。若旧报告依赖历史锚点，保持历史事实原样，单独生成本轮报告。
- 对三份 --list 分别要求命令成功、列表非空。用 Python 集合差复核 docs/evidence/waves/W0 下的 test_names_occt.txt 对 default、test_names_analytic_baseline.txt 对 analytic、test_names_occt_crate_w0.txt 对 default。再按包、测试目标和名称与前一轮比，防止同名测试被去重掩盖。缺失要解释、复审、补回。快测或全测要看原始分桶与新增误放行，不能只看退出码。
- FSEC 重建只能在隔离树执行。旧 L0 只检查 P0，另外查 P1、P2、未测项和新包检查。--full 若改变台账或测试输出污染跟踪文件，复核 diff。只允许证据和说明变动；产品、用例、配置变化重锁 candidate 重跑。按实际三构建更新计数，不能只刷新 default。UI 改动另跑 python tools/ui_gate/regen_manifest.py --check 和受影响的前端测试。无需给仅规划交付伪造三构建记录。
- 实际案例按 DESIGN.md 比对。外部材料只保留授权的匿名证据或散列索引。若缺依赖不得拿旧文件填充本轮。

## 4　签收、停止与恢复

每轮目录 docs/evidence/continuation/Wxx/ 存以下材料，工具要求的确切清单以 draft 为准。

| 材料 | 谁写、包含什么 |
|---|---|
| A1–C3 九个独立目录各自的 proven_red.json | 作者记录 base、命令、用例、前后退出码和差异；新协议/文档卡用能被否掉的错误输入或缺字段示例，不编造失败 |
| 各自 REPORT.md | 改动、真实输出、反例、风险、fixed / resolved / not_covered 的定义与数量 |
| 各自 REVIEW.md、replay.log | 新审查人、审查 SHA、独立预期、重放与故障注入结果、阻塞项清零、accepted 或 rework |
| ledger.json | candidate 完整哈希、missing 空数组、three_lists_ok、fsec_ok、docs_ok、negative_ok 布尔值，附来源、构建版本和命令退出码 |
| negative.json、DECISION.md | 所有本轮负样本的期望与实测、错误去向；当轮结论、已知缺口、责任人、复评日、下一条命令 |
| W04、W07、W10、W11 的 metrics.json | basis 取 external 或 personal，decision_supported、critical_false_pass、pairs。外部另含 teams、repeat_teams、paid_intent_teams、median_saving（小数）；个人另含 net_saved_minutes。附去重明细与批准依据。W11 再加 rollback.md、gate_s_full.json |

总控生成草稿，核实真实值后再另存 gate.json。不要把生成的空模板直接放进生效路径。

```powershell
python -X utf8 tools/continuation/plan.py draft $wave | Set-Content -Encoding utf8 "$ev/gate.draft.json"
python -X utf8 tools/continuation/plan.py next
```

draft 只计算现有证据摘要，缺文件留空。填候选 SHA、九个模块实际作者与审查人独立 ID、已合入的工作提交、verdict=accepted 和 decision。draft 自动填入已签收模块，九项不齐先补证。普通轮通过用 continue，W11 结束用 finish。只有确认签收才将完成的副本命名 gate.json，运行 next 检查通过后提交证据。若缺资料，允许 gate.json 只含 wave 与 decision=hold 或 stop，并在 DECISION.md 说明原因。恢复时先归档原决定与旧证据，补齐原因与实测，重新生成草稿，不可删除历史跳轮。证据同名文件变更会使摘要失效。

工具检查格式、必备材料、摘要、作者分离、祖先关系与部分门槛，不能替代事实审查。review 仅产生审查提示，take 才记在岗。preview 可看未来卡，不授予写入许可。每次恢复从集成分支执行 next，结合 BOARD 确认 in-flight 任务状态，重获所需资源锁。最后给用户汇报哪一版通过、哪些能力没有验证、实际节省、后续继续或停止依据。
