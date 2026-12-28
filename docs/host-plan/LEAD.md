# 下一位总控 Agent 的工作手册

## 可复制的实施指令

以下文字供取得实际实施授权后使用。当前交付本身不触发研发。

> 你负责 G:\newcad 的 AETHER-CAD 双平台试点。按 docs/host-plan/README.md、LEAD.md、TASKS.md 和 PROTOCOL.md 执行。允许在本地隔离工作树中创建分支，使用多名子代理并行开发不同模块、独立复核、测试和本地集成。先查已有树、未提交内容、可用席位、宿主前提和执行台账。先做 R0，当前 3 个动态席位依次先给 R01、R02、R03，独立复核优先，空位滚动补齐。以实际可用席位为准。不要启动旧 108 项调度，不合并旧 929b747。不要在用户会话安装、注册、保存、切换或关闭文档，不向外部发送数据。真实 CAD、许可和客户样件只在获准的隔离窗口使用。每张卡独占目录并交最小反例、提交号和日志。总控只负责公共接线和裁决，不自签。阶段决定引用真实证据，缺证暂停或转为独立文件试验。第一月最多做到 R2，R3 需要跨源需求和明确继续决定，R4 另行验收。每次中断保留原树、在途状态、失败证据和恢复命令。

## 先做只读检查

以下命令现在可以运行。用 x64 PowerShell 依次执行，原生命令每步核对 $LASTEXITCODE。预检加开关后仅临时编译接口声明，删除本次临时 DLL，不注册和加载。

```powershell
Set-Location G:\newcad
git status --short --branch
git worktree list --porcelain
git rev-parse HEAD
$plan = 'tools/host-plan/plan.py'
python -X utf8 $plan check
python -X utf8 $plan next --slots 3
python -X utf8 $plan brief R01
python -X utf8 $plan why R17
python -X utf8 tools/host-plan/example.py
python -X utf8 -m unittest discover -s tools/host-plan -p 'test_*.py' -v
& ./tools/host-plan/preflight.ps1 -CompileProbe
```

查看离线看板可直接打开交接包中 exports/AETHER-host-plan.html。更新卡片后在仓库根执行 python -X utf8 tools/host-plan/board.py 重建。默认演练只读 observations.json。重读九个 STEP 需在含本次数据的根目录，使用 Python 3.12 与 cadquery-ocp-novtk 7.9.3.1.1。已具备该库的独立解释器直接执行下面最后一行。若只使用本机原调查库，临时指定源目录。设置作用于本会话，建议执行完恢复。不要把原始 exports 视为 Git 工作树自动携带的内容。

```powershell
$prior = $env:PYTHONPATH
try {
  $env:PYTHONPATH = (Resolve-Path 'exports/mcp-benchmark-1224/inspect-lib').Path
  python -X utf8 tools/host-plan/example.py --measure
  if ($LASTEXITCODE -ne 0) { throw '检查样本或依赖版本，不能跳过量具' }
} finally { $env:PYTHONPATH = $prior }
```

## 开工次序

1. 确认授权与目录。只读核查未跟踪文件和已有分支。若计划未提交，在获得本地研发授权且确认归属后只把 docs/host-plan 与 tools/host-plan 放进隔离的计划基线；已有暂存内容另行保护。绝不能使用 git add . 或 reset/clean。不要提交原始模型、厂商 DLL 和试点名单。文档中的历史资料链接可能指向本机原仓库。使用交接包时核对样件摘要，保留数据与计划基线索引。
2. 从含计划的明确提交建立总控树。分支或路径存在时查证并恢复，不覆盖。以下仅为实施示例。总控树是唯一的台账写入点。

```powershell
$repo = (git rev-parse --show-toplevel).Trim()
$lead = Join-Path $repo '.worktrees/host-lead'
$base = (git rev-parse HEAD).Trim()
git worktree add -b host/integration $lead $base
if ($LASTEXITCODE -ne 0) { throw '先查已有集成树和分支' }
Set-Location $lead
$ev = 'docs/evidence/host-plan'
New-Item -ItemType Directory -Path $ev -ErrorAction Stop
Copy-Item -LiteralPath docs/host-plan/samples/state.empty.json -Destination "$ev/state.json"
python -X utf8 tools/host-plan/plan.py next --slots 3
```

3. 总控锁定协议与模拟基线。先建立公共目录和最小可编译入口。R01 提交正式格式后，更新依赖者的模拟输入和契约测试；跨目录改动由总控接线。不同模块不得同时写 sln、项目入口、全局依赖锁或注册脚本。每张卡的目录只允许一名作者，合并前核对该卡全部写域。
4. 每次 next 只给建议。为可用席位选卡，已有在岗不重复分配。固定身份的 3 席建议 2 实现加 1 纯复核；可随时释放身份时可先派 3 实现，第一项提交后替换为独立复核。资源充足时可用 9 席，R0 有 9 张互不依赖的卡。field 任务缺真实资料时先建空表再报阻塞，给其余模块让位。保留原树，不将模板当已收工单。
5. 从包含前置合入提交的最新合格基线建树。先查 git merge-base --is-ancestor <前置提交> <基线>。每个工作树的分支和目录加唯一尝试号。实际委派用宿主的 spawn_agent 或同等能力。将 brief 的输出补齐真实目录、起点、测试窗口和复现方法交给作者。拿到真实 ID 后登记 running。计划工具没有调用模型、写台账、管理工作树或验证真实授权的权限。

```powershell
$id = 'R01'
$base = (git rev-parse HEAD).Trim()
$tree = Join-Path $repo ".worktrees/host-$id-01"
git worktree add -b "host/$id-01" $tree $base
if ($LASTEXITCODE -ne 0) { throw '检查占用' }
python -X utf8 $plan brief $id
```

6. 每个提交回报后，核对作者树干净、git diff --name-status --no-renames <base> <sha>、git log <base>..<sha>，不接受暗带合并或超域改动。记 submitted，释放席位，运行 next 和 review <卡号>。复核人用 git worktree add --detach <独立路径> <sha>，独立复跑并在临时副本注入失败，不继承作者结论。复核人只交证据，不替作者修复。不得让盲测答案保管人去改量具。
7. 总控核对证据和 SHA 后，在干净集成树用 git merge --no-ff --no-edit <sha> 逐张合入。冲突、重写、接线改变语义都要重审。先合入再记 accepted，更新下一批基线，立刻运行 next。物理机窗口还要覆盖复核人和总控本人的活动，实际预约优先于队列提示。每次合入跑模块测试、共享契约与反例。原仓库门禁依改动范围另跑，若修改既有 Rust 则复查脚本是否跳回原树，按独立 target 执行对应默认与解析回归；禁止挪用历史数字。

## 单写者台账

[plan.py](../../tools/host-plan/plan.py) 只读 docs/evidence/host-plan/state.json。缺文件只预览全新状态。也可用 --state <路径> 显式指定副本。在临时副本编辑，先对副本运行 next --state，检查无误后由总控原子替换并归档旧版。与日志一道备份，证据提交独立于被测试候选。台账按 R0 至 R4 的顺序保存 decisions。以下是字段样式，尖括号必须换成真实值。

```json
{
  "tasks": {
    "R01": {
      "status": "accepted",
      "author": "<实际ID>",
      "tree": "<作者树绝对路径>",
      "base": "<40位提交>",
      "sha": "<工作提交>",
      "reviewer": "<独立ID>",
      "reviewed_sha": "<与工作提交一致>",
      "proof": "<本次复核证据索引>"
    }
  },
  "decisions": {}
}
```

| 状态 | 要保存的证据 | 如何释放或继续 |
|---|---|---|
| 未分配 | tasks 中无此项 | next 选择未占用且前置齐全的任务 |
| running | author、tree、base | 真实提交后补 sha，改 submitted |
| submitted | 已核准写域和工作提交 | 单独分配 reviewer，改 reviewing |
| reviewing | 审查人身份和复核树 | 通过则补 reviewed_sha、proof，核对合入后 accepted |
| blocked | 保留已有字段，增加 note，写前态、失败、输入和恢复命令 | 先确保工作已停，再释放席位。只丢审查人回 submitted。需返工时归档此尝试，换新树回 running |
| accepted | 模块 SHA、独立复验、合并记录、真实失败前后结果 | 解锁后继。上游出错时沿前置列递归暂停后继、归档后撤回未封阶段的相关项，修复后重验；已封版保留历史另出修订候选 |

每卡证据索引建议存于 docs/evidence/host-plan/<卡号>/<尝试号>/，包含命令、时间、机器版本、退出码、原始日志摘要、变更范围、实际作者、复核人和验证过的提交。上游撤销后不能把旧实现直接当新树基础。应从最近的无缺陷基线开修复树，选择性合回仍有效的无关模块，核实依赖。禁止在原树做破坏性清理。故障和配额耗尽时总控先做自己的接线、文档和证据复查，记录在途目录与下一个真实可运行命令。

## 阶段封版

只有当前阶段九张卡都有实际交付和独立证据、总控接线和阶段级复测通过，且 [试点门槛](PILOT.md) 满足，才写 decisions 对应项。字段为 decision、owner、proof、candidate，candidate 为完整候选提交。R0–R3 使用 continue，R4 才可 finish。hold 与 stop 可提前记录，写明尚缺证据、责任人、复评时间。R2 未证明跨平台需求时不进入 R3。选择收缩路线时保留 hold 或 stop 并另起版本化执行图，不能靠假签收跳过未做的模块。

工具只检查结构、依赖、占用和显式阶段决定。总控必须实际复查 proof、提交祖先、操作权限与试点数据。不要将 next 没有输出等同于通过。每次交接报告当前基线、已验范围、待验证事项、机器窗口、样本缺口、真实累计成本、停止原因及下一条命令。
