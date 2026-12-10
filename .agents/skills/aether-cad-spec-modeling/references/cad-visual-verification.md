# AETHER-CAD 多视角与 CATIA V5 可视化验收规范

> 原则：**任何 CAD 总装或复杂功能件，不经“内部 + 外部 + 剖切”视觉读图审查，不许宣称完成。**

---

## 1. 两层视觉防线

### 防线 A：AETHER-CAD 内置 VLM 多视角（快循环，单件阶段）
每次通过 `aether-mcp` 修改 `.aether` 单件后立即调用：
1. `aether_render_multiview_vlm_sheet`（绝不启用 `allow_mock`）— 查看 Top / Front / Right X-Ray / Isometric 四象限，重点盯：
   - 孔是否穿透、方向是否朝向正确一侧；
   - 翅片/折边/凸台有没有上下装反；
   - 表面是否存在不正常的三角剖分乱线（`FACETED_BREP` 迹象）。
2. `aether_render_section_cut` — 校验截面闭合轮廓与壁厚/槽深，避免假实体或实体穿刺。

### 防线 B：CATIA V5 桌面实测验收（总装阶段 & 重大改版必跑）
针对本机 Windows 环境实证踩坑记录，自动化驱动 **CATIA P3 V5-6R2022** 遵循以下铁律：

1. **必须走交互式计划任务拉起，严禁在无桌面 Session 0 直启**：
   - 目标快捷方式：`CATSTART.exe -run "CNEXT.exe" -env CATIA_P3.V5-6R2022.B32 -direnv "G:\ProgramData\DassaultSystemes\CATEnv" -nowindow`
   - 在非交互 shell 中直启 `CNEXT.exe` 会触发 Graphics Driver `0xC0000005` 段错误；必须通过 `Register-ScheduledTask`（`-LogonType Interactive`、`ExecutionTimeLimit = PT0S`，且不加 `-RunLevel Highest` 以防无管理员权限拒批）在 `WinSta0\Default` 拉起并常驻。
2. **开机弹窗与高分屏（175% DPI）避坑**：
   - P/Invoke 截图或定位前**必须先调用 `[Win32]::SetProcessDPIAware()`**，否则 3200×2076 桌面坐标系按 175% 错位；
   - 启动后依次用 UIAutomation 识别并关闭 `热启动`（点 `确定`）与 `欢迎使用 CATIA V5`（点 `关闭`）模态框，再用 `^o` 或 `打开...` 打开 `.stp`，用 `CharSet=Unicode` 的 `WM_SETTEXT` 写入反斜杠路径并点 `ID=1`（`打开(O)`，避开“以只读方式打开”）。
   - 等待 `C:\Users\<user>\AppData\Local\DassaultSystemes\CATReport\<name>.rpt` 生成并读完确认 **0 KO / 0 失败**，再关闭“完成转换”提示框。
3. **点击 CATIA 工具栏必须用 DPI-aware 真实鼠标 + 等动画落稳**：
   - `PostMessage(WM_LBUTTONDOWN)` 对 CATIA 自绘 `CATDlg` 工具栏按钮无效，须取 UIA `BoundingRectangle` 中心坐标后用 `SetCursorPos + mouse_event` 真实点击；
   - 点击 `快速查看`（`QuickView1..7`）后必须等待 **$\ge 1100\text{ ms}$** 让 CATIA 相机平滑动画停稳后再 `全部适应` 并截图，否则会截到斜角半途画面。
4. **必截四类图（缺一不可）**：
   1. **外部七视角**：等轴测、+X、-X、-Y、+Y、顶、底（查包络、裙边、`FACETED_BREP` 三角网、空孔、悬空外件）；
   2. **内部剖切视角**：通过 `Ctrl+F` 搜索并隐藏顶盖、至少一侧板与盖板紧固件，截等轴测与正侧视（查汇流排接触、线束端接、隔板遮蔽高）；
   3. **关键子装配特写**：单独打开模组/高压区/热管理/线束子装配 `.stp` 截等轴测+俯/仰视图（查翅片朝向、母排接点、拉杆位置、NTC/BMS 支撑）；
   4. **结构树检查**：直接目视 CATIA 左侧特征/规格树，确认无 `NAUO` 单层大杂烩与 `*_Sub*` / `*_Union*` 脏名称。
5. **收尾纪律**：仅注销临时脚本任务（如 `FsecDiagWindows`），保留 CATIA 实例供用户人工量测（Tools → Measure Between / Analyze → Clash）。
