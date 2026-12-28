# SOLIDWORKS 只读入口实施说明

**首个可验收动作是工程师在 SW 2022 任务窗格中选取批准的旧 STEP、待交 STEP 和已冻结的工单，查看实际差异及工单判定，关闭窗格后原文档不变。** 无需转换原生文件。入口故障时，独立客户端能提交完全相同的输入，得到相同的工程结论。

## 已核实的本机起点

只读检查了注册表、文件、构建工具与互操作程序集的公开成员。[本机预检记录](samples/preflight.json) 中的通过仅指 [C# 接口探针](../../tools/host-plan/InteropProbe.cs) 编译成功。完整插件尚未构建、注册或加载，未启动 SW，未核实许可证、导出设置或客户部署权限。

| 项目 | 本机观察 | 对实施的影响 |
|---|---|---|
| 主版本 | `SldWorks.Application` 与 `.30` 的 LocalServer32 均指向 `D:\Program Files\SOLIDWORKS Corp\SOLIDWORKS\SLDWORKS.exe`，文件版本 30.5.0.0049 | 先验这一台的 2022 SP5。由插件连接回调取得当前实例，严禁重新创建或猜测活动实例。 |
| 另一版本 | `.33` 的注册指向 `G:\sw\SOLIDW~1\SLDWORKS.exe`，核查时文件不存在 | 留作以后单列的兼容测试，禁用该注册项作为回退。不要修注册表。 |
| 托管接口 | 主安装目录 `api\redist` 中 `SolidWorks.Interop.sldworks.dll`、`SolidWorks.Interop.swpublished.dll`、`SolidWorks.Interop.swconst.dll` 均为 30.5.0.49 | 只用同一安装的三件套，按项目属性指定路径。忽略其他产品子目录中的版本，禁止提交厂商 DLL。 |
| 工具链 | VS 2022 Build Tools 的 MSBuild 17.14.60、Roslyn、NuGet.targets、Framework64 RegAsm 存在。Framework v4 Full 的 Release 为 534296。`dotnet --list-sdks` 为空，常规 v4.8 引用程序集目录与本机相应 NuGet 缓存未找到 | 使用传统非 SDK 风格 C# 项目和 MSBuild。补齐编译用的引用程序集后再判断可构建性。只安装运行时不能闭合构建链。 |

接手时先复查。以下 PowerShell 仅核对文件，不触发 SW。其他电脑先按相同 ProgID 的 CLSID 和 LocalServer32 定位主程序，替换路径。

```powershell
$sw = 'D:\Program Files\SOLIDWORKS Corp\SOLIDWORKS'
$pia = Join-Path $sw 'api\redist'
$msb = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\MSBuild\Current\Bin\MSBuild.exe'
(Get-Item -LiteralPath (Join-Path $sw 'SLDWORKS.exe')).VersionInfo.FileVersion
foreach ($component in @('sldworks','swpublished','swconst')) {
  $file = Join-Path $pia "SolidWorks.Interop.$component.dll"
  [System.Reflection.AssemblyName]::GetAssemblyName($file).FullName
  Get-FileHash -LiteralPath $file -Algorithm SHA256
}
& $msb -version -nologo
```

## 从无宿主测试到真实侧栏

以下均为待建产物。代码位于 `apps/hosts/solidworks/`。不在插件进程中加载几何内核，不让模型直接调用 COM。共享队列、请求和结果均按总控冻结的公共协议实现。

1. **先做可脱离 SW 的窗格逻辑。** 在无厂商引用的项目中隔离选文件、显示范围、提交、取消、查看报告和重试。输入区显示两份文件的角色、大小、摘要短码和工单版本，避免选反。判断页固定显示“仅针对所选 STEP”。每条规则展示期望、实测、单位、容差、证据位置、未覆盖项。用内存模拟队列验证双击去重、取消、过期、乱序、后端离线和坏报告。结果不匹配时进入 `review`，不复用上一次通过记录。
2. **建立最小插件外壳。** C# WinForms，目标 .NET Framework 4.8、x64。只有加载类暴露 COM，固定专属 GUID，禁用自动注册、构建后脚本和默认自启动。三份 PIA 采用 `HintPath` 引用，关闭嵌入互操作类型，先在测试机验证宿主加载同版 PIA。缺编译引用时用已批准源固定 [Microsoft.NETFramework.ReferenceAssemblies.net48 1.0.3](https://www.nuget.org/packages/Microsoft.NETFramework.ReferenceAssemblies.net48/1.0.3)，设为仅构建依赖。无法恢复则在具备开发包的构建机编译，继续无宿主测试。不可用运行时 DLL 冒充引用程序集。
3. **连接与卸载。** 实现 [ISwAddin.ConnectToSW](https://help.solidworks.com/2022/english/api/swpublishedapi/SOLIDWORKS.Interop.swpublished~SOLIDWORKS.Interop.swpublished.ISwAddin~ConnectToSW.html) 和 `DisconnectFromSW`。读取回调传入实例的版本和进程号，核对支持矩阵，再调用 `SetAddinCallbackInfo2`。用 [CreateTaskpaneView3](https://help.solidworks.com/2022/English/api/sldworksapi/SolidWorks.Interop.sldworks~SolidWorks.Interop.sldworks.ISldWorks~CreateTaskpaneView3.html) 与六种尺寸图标建立窗格，用本机 PIA 已核对的 `DisplayWindowFromHandlex64` 挂载 WinForms 控件。逐项检查返回值。失败则逆序释放已创建对象，返回连接失败。卸载时禁用新请求，停止定时器、解除订阅、忽略迟到回调、调用 `DeleteView`、释放控件。禁止关宿主、关用户文档或强制释放共享 RCW。
4. **接后台。** 文件复制、摘要和队列操作放在宿主外或后台线程。只传不可变值，所有 SW COM 调用和控件更新留在宿主 UI 线程。提交后立即允许继续工作。输入在复制中改变、工单被替换、响应与该次输入不匹配、进程崩溃、超时或用户取消时均不能显示有效通过。重试使用新任务，旧报告只读。只有确定违反已冻结要求才显示 `block`，有充分证据覆盖全部适用要求才显示 `pass`。

项目建成后，建议将构建入口固定为下例，从仓库根目录运行，沿用上面变量。先生成 DLL 和独立的无宿主测试程序，再进行有权限的隔离机注册演练。例中的解决方案与属性需要实现方创建。

```powershell
& $msb 'apps\hosts\solidworks\Aether.SolidWorks.sln' -restore -t:Build -p:Configuration=Release -p:Platform=x64 "-p:SwInteropDir=$pia" -p:RegisterForComInterop=false
if ($LASTEXITCODE -ne 0) { throw '停止宿主测试，归档构建日志' }
```

## 文件验收与原生文档绑定分开交付

- **首版只看文件。** 未打开文档也能选文件。若显示当前宿主上下文，只读 `IActiveDoc2`、文档类型、路径、保存标志和活动配置。脏文档、未保存件、图纸或装配均不得推断与所选零件相同。禁止调用保存、重建、激活、切换配置或提交 PDM。文件通过时只能写“所选 STEP 通过，未验证原生文档来源”。
- **后续专门验证绑定。** 仅从已保存且干净的单零件开始。冻结宿主版本、进程与会话、文档身份和路径、磁盘摘要、活动配置、`GetUpdateStamp`、保存标志、导出设置及输出摘要。更新标记只用于检测变化。导出前、后和报告展示时复核，切换文档或配置、文档关闭、重建、未保存更改、同名不同路径、文件被覆盖都撤销关联。单凭相同文件名、哈希或时间戳不能证明来源。
- **证明链缺口即转人工。** 需要在独立受控会话、无外部引用的测试副本上，证明指定配置在指定设置下导出的那份 STEP 与送验摘要一致。导出错误和未知警告逐条归档。未实现该链路前维持文件模式，不承诺原生模型或特征树通过。原生写回须另立需求和回滚验证。

## 上机验收与撤回

| 关口 | 执行人和证据 | 失败处理 |
|---|---|---|
| 无 SW | 作者用模拟宿主和队列重放正常、错误、过期与断线。独立复核人破坏任务匹配条件，确认测试失败 | 单测未识别错配则禁止上机 |
| 加载 | 在获准且有合法席位的隔离机，用可撤销安装流程单独注册 x64 COM 和 SW AddIns 条目，记录 GUID、位置、版本、变更前快照。仅打开[当前会话加载](https://help.solidworks.com/2022/English/solidworks/sldworks/t_add_ins.htm)，连续装载卸载三次 | 权限不足、程序集加载失败、重复窗格、残留回调或异常退出均阻断插件发布，保留独立入口 |
| 比对 | 用同一已冻结工单和同一文件从独立客户端及侧栏分别提交。验证 B→C 许可移孔通过、冻结孔位时阻断、C 跨来源等实体无材料差、缺工单转人工。复核每项决策和证据，不强求时间或任务号相等 | 对任一误放行或误绑定停止试点，归档最小复现 |
| 隔离 | 操作者在任务运行时切换文档、关窗格、取消请求和中止测试工作进程。检查宿主可操作、无回写、无自动保存、无晚到结果覆盖。记录测试前后文件摘要、配置、脏标志、打开文档集合与人工动作 | 发生未授权状态改变立即停测，保留原文档，禁用插件，转独立客户端 |
| 撤回 | 卸载后用原安装器回滚本插件登记，检查启动项与注册快照，重新启动测试会话验证无残留，保留用户报告 | 不删除整个 AddIns 分支，不结束其他 SW 进程，不覆盖用户设置 |

版本承诺按 **宿主主版本 × 服务包 × 插件构建 × 互操作程序集 × 加载/取消/卸载证据** 逐行签收。首行锁定 30.5。后续有真实用户使用其他版本时再扩展。任何版本只要未通过该行复测，入口仍保持独立文件模式。
