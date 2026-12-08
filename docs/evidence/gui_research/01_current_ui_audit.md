# AETHER-CAD GUI 现状审计（01_current_ui_audit）

- 审计对象：`apps/workbench-ui`（React 19 + Vite 6 + Tailwind 3.4 + three 0.170 + zustand 5）
- 基线：`master` @ `7a9e579`；只读主树，未读取 `.worktrees/`
- 审计者：ui-audit（只调研，未改动任何源码）
- 基线测试实测：`vitest run` → **2 files / 58 tests 全绿，12.39s**（复现命令见 §4.5 / 附录 B）
- 打包链：`dist/`（3 个文件，738 KB JS + 13.8 KB CSS + 539 B HTML）→ `crates/aether-app/build.rs` `include_bytes!` → `crates/aether-app/src/ui.rs` 以 `/` 提供，字节由 `apps/workbench-ui/prebuilt.integrity.sha256` 钉死

---

## ① 现状清单

### 1.1 文件规模总览（全部 `src/**`，共 22 文件 / 4335 行）

| 层 | 文件 | 行数 | 角色 | 备注 |
|---|---|---|---|---|
| 入口 | `src/main.tsx` | 10 | `ReactDOM.createRoot` + `StrictMode` | 无 Provider、无 Router、无 ErrorBoundary |
| 入口 | `index.html` | 12 | 单页壳 | `lang="en"`、`class="dark"`（但无 `dark:` 变体，见 DS-3）、无 favicon |
| 入口 | `src/App.tsx` | 212 | 顶部工具栏 + 三栏网格 + 底部时间轴 | 唯一"布局"组件，所有全局控件挤在 header |
| 样式 | `src/index.css` | **3** | 仅 `@tailwind base/components/utilities` | 全仓无一行自定义 CSS/变量/字体/动效 |
| 样式 | `tailwind.config.js` | 6 | `theme.extend = {}` | 无 token、无 darkMode 策略、无插件 |
| 状态 | `src/store/cadStore.ts` | **640** | zustand 单 store：29 字段 + 27 动作 | 承载业务、网络、几何、选择、播放全部 |
| 网络 | `src/api/backendClient.ts` | **362** | 7 个 HTTP 方法 + 64 字节二进制网格解码 | 无超时、无重试、无 AbortController、无 token 化 evaluate |
| 3D | `src/components/Viewport3D.tsx` | **471** | 手写 three.js 场景（非 react-three-fiber） | 自建 orbit/pan/raycast/brush/裁剪 |
| 面板 | `src/components/AutoParamPanel.tsx` | 67 | `@param` 参数滑杆 + 公差徽标 | 唯一有 aria 的组件 |
| 面板 | `src/components/ConstructiveTimeline.tsx` | 124 | 4D 构建时间轴 + 播放器 | `setInterval(40ms)` 驱动 |
| 面板 | `src/components/SpatialChatBox.tsx` | 100 | 锚点列表 + VLM/GitDiff 按钮 + 提示词框 | 提示词框**无提交通道** |
| 面板 | `src/components/AstCodeEditor.tsx` | 29 | 裸 `<textarea>` 编辑 AetherScript | 无行号/高亮/诊断 |
| 面板 | `src/components/Git3DDiffView.tsx` | 22 | 3D Git 体积 diff 卡片 | **硬编码假数据** `+4,200 mm³` |
| 面板 | `src/components/MockDataBadge.tsx` | 23 | MOCK DATA 诚实徽标 | 产线唯一"数据来源"标识 |
| 逻辑 | `src/lib/format.ts` | 155 | 单位换算/数字/公差/体积格式化 | 7 个导出函数**零 UI 调用**（死代码） |
| 逻辑 | `src/lib/meshSource.ts` | 151 | 二进制/JSON 双路网格源 + 资源释放 | 设计良好，重构应保留 |
| 逻辑 | `src/lib/params.ts` | 45 | 按 byte span 回写参数字面量 | 依赖后端 span，稳 |
| 逻辑 | `src/lib/semanticSelector.ts` | 25 | 面法向 → `faces(normal ~ ...)` 选择器 | 朴素但真实 |
| 逻辑 | `src/config/runtime.ts` | 25 | `VITE_USE_MOCK` / `VITE_BACKEND_URL` | 构建期常量 |
| 类型 | `src/types/contracts.ts` | 112 | 与 Rust 契约对齐的 TS 类型 | 9 个契约接口 |
| Mock | `src/providers/aerospaceValveMockProvider.ts` | 393 | 离线假场景（几何/导出/VLM 报告） | 产线被 `.stub.ts` 别名替换 |
| Mock | `src/providers/aerospaceValveMockProvider.stub.ts` | 73 | 产线抛错存根 | 导出签名必须与真实 provider 一致 |
| 测试 | `src/workbench.test.ts` | 1124 | 56 个用例（store/API/2 组件） | 见 §4 |
| 测试 | `src/App.test.tsx` | 59 | 2 个用例（壳层装配） | Viewport3D 被 mock 成 `null` |
| 测试 | `src/test/{fixtures,setup}.ts` | 102 | store 夹具 + 清理钩子 | |

合计：产品代码 **3152 行**（含 mock 393 行），测试 **1183 行**。测试/产品比 ≈ 0.38，但**组件级测试仅覆盖 2/8 个组件**。

### 1.2 组件清单（职责 / 依赖 / store 读写 / 后端）

| # | 组件 | 文件:行 | 职责 | 直接依赖 | 读 store | 写 store | 后端调用 |
|---|---|---|---|---|---|---|---|
| 1 | `App` | `App.tsx:12-210` | 壳层：启动探测、header 工具栏（9 个控件簇）、12 栅格三栏、底部时间轴 | 7 个子组件、lucide(`Download,Eye,Layers`) | `showGhostVolumes, showZebraStripes, sectionCutZ, backendStatus, backendUrl, mockMode, mockDataReady, lastError, sketchMode` | 11 个动作 | 启动 `connectBackend` / `ensureMockDataLoaded`；导出 4 键 |
| 2 | `Viewport3D` | `Viewport3D.tsx:52-471` | 手写 three.js：场景/光照/网格/幽灵体/裁剪面/拾取/轨道/激光笔 | `three`、`meshSource`、`semanticSelector`、`format` | 13 个字段 | 6 个动作 | `GET /api/snapshot/:i/binary`、`GET /api/anchors`(间接)、`POST /api/anchors` |
| 3 | `AstCodeEditor` | `AstCodeEditor.tsx:4-29` | 源码编辑（裸 textarea）+ 当前行号徽标 | 无 | `sourceCode, steps, activeStepIndex` | `setSourceCode` | 间接：live 模式每次按键 → `POST /api/evaluate` |
| 4 | `AutoParamPanel` | `AutoParamPanel.tsx:5-67` | 按 `group` 分组的参数滑杆 + 值 + 公差 | `format` | `parameters` | `updateParameterValue` | 间接 `POST /api/evaluate`（每次拖拽） |
| 5 | `ConstructiveTimeline` | `ConstructiveTimeline.tsx:6-124` | 4D 回放：播放/暂停/步进/速度/Growth 滑杆/特征卡列表 | `format`、lucide(4) | `steps, activeStepIndex, growthProgress, isPlaying, playbackSpeed` | 4 个动作 | 无（切步触发 Viewport3D 的 mesh 拉取） |
| 6 | `SpatialChatBox` | `SpatialChatBox.tsx:4-100` | @SpatialAnchor chip 列表（点选/删除）+ VLM 审计 + 3D Git Diff + 提示词输入 | 无 | 9 个字段 | 4 个动作 | 间接 `GET/DELETE /api/anchors` |
| 7 | `Git3DDiffView` | `Git3DDiffView.tsx:4-22` | git diff 模式下的体积增减卡 | 无 | `gitDiffMode, steps, activeStepIndex` | — | 无 |
| 8 | `MockDataBadge` | `MockDataBadge.tsx:9-21` | mock 模式红色告示 | 无 | `mockMode` | — | 无 |

真实渲染树（`App.tsx:93-208`）：

```
<div h-screen w-screen flex-col overflow-hidden>
  <header>  [AETHER-CAD L6][MockDataBadge][ISO 10322-21 徽标][后端状态按钮][错误 chip]
            [2D Sketch][Ghost Booleans][Class-A Zebra][Cut Z 滑杆][.STP][.IGS][.DXF][.SVG] </header>
  <div grid-cols-12>
    col-3  <AstCodeEditor/>                       ← 源码
    col-6  <Viewport3D/>                          ← 3D
    col-3  <AutoParamPanel/><Git3DDiffView/><SpatialChatBox/>  ← 右栏（纵向滚动）
  </div>
  <ConstructiveTimeline/>                          ← 底部固定
</div>
```

### 1.3 store 状态字段（29 个，`cadStore.ts:122-215` / 初值 `217-254`）

| 字段 | 类型 | 初值 | 写入者 | UI 消费者 | 判定 |
|---|---|---|---|---|---|
| `sourceCode` | `string` | `""`（mock 启动后填充） | `setSourceCode`/`updateParameterValue`/`ensureMockDataLoaded`/`syncWithBackend` | AstCodeEditor | 活 |
| `parameters` | `UiParameterContract[]` | `[]` | 同上 + evaluate | AutoParamPanel | 活 |
| `steps` | `ConstructiveStepSnapshot[]` | `[]` | 同上 | Timeline/Viewport/AstCode/Git3D | 活 |
| `activeStepIndex` | `number` | `0` | setActiveStepIndex/增删步 | Timeline/Viewport/AstCode/Git3D | 活 |
| `growthProgress` | `number` | `1.0` | setGrowthProgress | Timeline/Viewport | 活 |
| `isPlaying` | `boolean` | `false` | togglePlayback | Timeline | 活 |
| `playbackSpeed` | `number` | `1.0` | setPlaybackSpeed | Timeline | 活 |
| `showGhostVolumes` | `boolean` | `true` | toggleGhostVolumes | App/Viewport | 活 |
| `showZebraStripes` | `boolean` | `false` | toggleZebraStripes | App/Viewport | 活（名实不符，见 VP-9） |
| `sectionCutZ` | `number` | `50.0` | setSectionCutZ | App/Viewport | 活 |
| `hoveredFaceId` | `number \| null` | `null` | setHoveredFaceId | Viewport | 活（但**无任何读数**，见 VP-2） |
| `selectedFaceIds` | `number[]` | `[]` | toggleSelectedFaceId | Viewport | 活（仅改材质色，无面板） |
| `spatialAnchors` | `SpatialAnchorContract[]` | `[]` | add/refresh/remove | SpatialChatBox | 活 |
| `anchorsSyncError` | `string \| null` | `null` | 锚点 3 动作 | SpatialChatBox | 活 |
| `anchorsSyncing` | `boolean` | `false` | 锚点 3 动作 | SpatialChatBox | 活 |
| `gitDiffMode` | `boolean` | `false` | toggleGitDiffMode | Git3DDiffView | 活（输出假数据） |
| `vlmReportMessage` | `string \| null` | `null` | triggerVlmAudit | SpatialChatBox | 活（live 恒为"不支持"） |
| `backendUrl` | `string` | `http://127.0.0.1:7878` | setBackendUrl | 仅读 | **`setBackendUrl` 无入口 → 不可配置**（IA-4） |
| `backendStatus` | `"mock"\|"offline"\|"syncing"\|"live"\|"error"` | 依 mock | connect/sync/锚点 | App | 活（仅 4 态可见，"offline" 与 "error" 视觉不同但语义重叠） |
| `sketchMode` | `boolean` | `false` | toggleSketchMode | App/Viewport | 活（只切俯视相机，见 IA-6） |
| `mockMode` | `boolean` | `IS_MOCK_MODE` | 启动期 | App/Badge/Store | 活 |
| `geometryRevision` | `number` | `0` | 7 处递增 | **无消费者** | 只被测试断言（死字段，可作 render key） |
| `pendingBackendSync` | `boolean` | `false` | evaluate 前后 | **无消费者** | **无 loading 反馈**（UX-6） |
| `lastError` | `string \| null` | `null` | connect/sync/export | App header chip | 活（唯一错误通道） |
| `activeDecodedMesh` | `DecodedMeshPacket \| null` | `null` | loadBinaryMeshForStep/evaluate | Viewport | 活 |
| `activeDecodedMeshStepIndex` | `number \| null` | `null` | 同上 | Viewport | 活 |
| `meshLoading` | `boolean` | `false` | 同上 | Viewport | 活 |
| `meshLoadError` | `string \| null` | `null` | 同上 | Viewport | 活 |
| `mockDataReady` | `boolean` | `!IS_MOCK_MODE` | ensureMockDataLoaded | App | 活 |

### 1.4 store 动作（27 个）与失败表现

| 动作 | 定义 | 触发点 | 网络 | 失败表现 | 问题 |
|---|---|---|---|---|---|
| `ensureMockDataLoaded` | `256-282` | App 启动(mock) | 动态 import | `backendStatus="error"` + `lastError` | ok |
| `setSourceCode` | `284-308` | textarea `onChange` | live 且已 live：**每次按键** `syncWithBackend(code)` | 错误仅进 header | **无 debounce**（PERF-2） |
| `updateParameterValue` | `310-341` | 滑杆 `onChange` | live：**每次拖拽像素**都 POST | 同上 | 无节流（PERF-2） |
| `addFeature` | `343-355` | **无 UI 调用** | — | — | 死能力（IA-2） |
| `updateFeature` | `357-368` | **无 UI 调用** | — | — | 死能力 |
| `removeFeature` | `370-382` | **无 UI 调用** | — | — | 死能力（无删除特征） |
| `setActiveStepIndex` | `384-387` | Timeline 卡片/步进 | — | — | clamp 正确 |
| `setGrowthProgress` | `389` | Growth 滑杆/播放器 | — | — | ok |
| `togglePlayback` / `setPlaybackSpeed` | `390-391` | Timeline | — | — | ok |
| `toggleGhostVolumes` / `toggleZebraStripes` / `toggleSketchMode` | `392-394` | header 3 按钮 | — | — | 无 aria-pressed |
| `setBackendUrl` | `396-402` | **无 UI 调用** | 重置为 offline | — | 不可配置后端 |
| `connectBackend` | `404-422` | App 启动 / header 按钮 | `GET /api/health` | `backendStatus="error"`+chip | 无超时，无重试；`syncing` 可永久卡住（NET-3） |
| `syncWithBackend` | `424-480` | setSourceCode/updateParameter/header | `POST /api/evaluate` | 同上，保留旧 steps | **无请求序号**：慢响应可覆盖新状态（NET-4） |
| `loadBinaryMeshForStep` | `482-518` | Viewport effect | `GET /api/snapshot/:i/binary` | `meshLoadError` + 回落 JSON | 有 token，实现最好的一处 |
| `setSectionCutZ` | `520` | header 滑杆 | — | — | 无数字输入 |
| `setHoveredFaceId` | `521` | pointermove | — | — | 每次移动都触发全场景重建（PERF-1） |
| `toggleSelectedFaceId` | `522-527` | click | — | — | 空点击会选中 `faces[0]`（VP-4） |
| `addSpatialAnchor` | `528-552` | Alt+拖拽结束 | `POST /api/anchors` | `anchorsSyncError` | id 用 `length+1` 生成 → 删除后冲突 409（VP-6） |
| `refreshSpatialAnchors` | `554-571` | Viewport 挂载 / 按钮 | `GET /api/anchors` | `anchorsSyncError` | ok |
| `removeSpatialAnchor` | `573-593` | chip × | `DELETE /api/anchors/:id` | `anchorsSyncError` | 无确认对话框 |
| `toggleGitDiffMode` | `594` | 按钮 | — | — | 展示硬编码假体积 |
| `triggerVlmAudit` | `596-612` | 按钮 | **无**（live 直接返回"未暴露"） | 文案进 `vlmReportMessage` | 假按钮（HON-2） |
| `clearLastError` | `614` | 错误 chip 点击 | — | — | 唯一错误可关闭 |
| `exportManufacturingFileAsync` | `616-639` | 4 个导出按钮 | `POST /api/export/:kind` | `lastError` + 抛出 | 无 progress；`.SVG` 在 mock 必抛 |

### 1.5 后端调用矩阵（前端实际使用 / 内核已暴露）

| 客户端方法 | 方法与路径 | 触发时机 | 失败时 UI 表现 | 超时/取消 |
|---|---|---|---|---|
| `health` `backendClient.ts:259-266` | `GET /api/health` | 启动（非 mock）、header 按钮 | header chip `⚠ Cannot reach...`，按钮变 `CONNECT BACKEND` | ❌ 无 |
| `evaluate` `:269-284` | `POST /api/evaluate {source_code}` | 源码每次按键、参数每次拖拽、header 按钮 | 保留旧 steps，chip 报错，`backendStatus="error"` | ❌ 无 |
| `fetchSnapshotMesh` `:287-293` | `GET /api/snapshot/:i/binary` | 切步/换步（Viewport effect） | 视口左下 `Binary mesh unavailable — rendering JSON fallback`（`Viewport3D.tsx:460-468`） | ❌ 无（有 token 防串号） |
| `fetchSpatialAnchors` `:296-308` | `GET /api/anchors` | Viewport 挂载、↻ 按钮 | 右栏 `Anchor sync failed: …`（`SpatialChatBox.tsx:51-58`） | ❌ 无 |
| `createSpatialAnchor` `:311-323` | `POST /api/anchors` | Alt+拖拽笔刷结束 | 同上 | ❌ 无 |
| `deleteSpatialAnchor` `:326-331` | `DELETE /api/anchors/:id` | chip × | 同上 | ❌ 无 |
| `exportManufacturing` `:334-353` | `POST /api/export/:kind` | header 4 按钮 | header chip；**无任何"导出中"提示** | ❌ 无 |

`request()` 统一实现（`:235-256`）：只有 `throw new BackendError`，**无 AbortSignal、无 timeout、无重试、无并发去重**。`ExportResponse.filename` 拼成 `AetherPart_<kind>.stp`（`:349`），`part_name` 在 `cadStore.ts:631` 硬编码 `"AetherPart"` —— 用户无法命名零件。

内核已暴露但前端**完全未接**的 HTTP 通道（`crates/aether-app/src/server.rs`）：

| 端点 | 能力 | 前端是否调用 |
|---|---|---|
| `POST /api/import/stp`、`/api/import/step` | STEP 导入 | ❌ |
| `POST /api/import/dxf` | DXF 导入 | ❌ |
| `POST /api/import/igs`、`/api/import/iges` | IGES 导入 | ❌ |
| `POST /api/scan` | 参数扫描 / 设计表（`aether_parameter_sweep`） | ❌ |
| `POST /api/drawing/summary` | 参数化 2D 图纸元数据 | ❌ |
| `POST /api/export/drawing_dxf`、`/api/export/drawing_svg` | 参数化工程图（含 DIMENSION/TEXT） | ❌ |
| `POST /api/export/stl`、`/api/export/hlr_dxf` | STL / HLR DXF | ❌（`ManufacturingExportKind` 里有，`App.tsx` 无按钮） |
| `POST /api/mcp` | 8 个 MCP 工具（`aether_inspect_ast_and_params`、`aether_apply_code_patch`、`aether_import_*`、`aether_export_manufacturing_bundle`、`aether_parameter_sweep`、`aether_get_spatial_anchors`） | ❌ |

**结论：内核 14 条 HTTP 路由，前端只接了 7 条（其中 1 条是 health）；能力暴露率 ≈ 50%，而"导入 / 参数扫描 / 工程图 / 代码补丁"四条关键用户任务在前端为零入口。**

---

## ② 功能缺口（按用户任务分类）

| 用户任务 | 当前状态 | 缺口（具体） | 内核是否已具备 |
|---|---|---|---|
| **打开/导入零件** | 无入口 | 无文件菜单、无拖拽导入、无 `File > Open`；`/api/import/*` 三条通道全空 | ✅ 具备 |
| **新建/编辑几何** | 只能改字面量 | 无草图、无特征树增删改（`addFeature/updateFeature/removeFeature` 零调用）、无布尔/拉伸/孔/倒角命令、无基准面/轴 | ✅ 具备（DSL） |
| **参数化编辑** | 仅滑杆 | 无数字输入框、无"恢复默认值"、无单位切换、无公差编辑（只读展示）、无参数搜索/过滤、`step` 固定 0.5（`mockProvider:99`） | 部分 |
| **设计表 / 参数扫描** | 无 | 无表格视图、无 sweep 配置、无结果对比 | ✅ `/api/scan` |
| **检查 / 测量** | 无 | 无测量工具（距离/角度/半径）、无质量属性面板（体积/面积/重心/惯量虽在契约里但只显示总体积）、无干涉检查、无截面属性、无间隙 | 部分（契约含 `faces/edges/computed`） |
| **PMI / 公差** | 只读徽标 | 只能看 `±0.021`，不能编辑、不能定位到源行、无 GD&T 符号 | 部分 |
| **工程图 / 出图** | 无 | 无 2D 图纸视图、无剖视/局部放大、无标题栏/BOM、无尺寸标注交互；`/api/drawing/*` 与 `drawing_dxf/svg` 全空 | ✅ 具备 |
| **视图控制** | 拖拽 + 滚轮 | 无标准视图（前/后/上/下/左/右/等轴）、无视图立方、无"缩放到适合"、无投影模式（正交/透视）、无显示样式（着色/线框/隐藏线/透明）、无剖切面编辑（只能 Z 值）、无多视口 | 前端能力 |
| **选择 / 高亮** | 单面点选 | 无 pre-highlight 语义（hover 与 select 只改整体材质色）、无面/边/顶点过滤、无框选、无"选择同特征/同法向"、无选择集面板、无透明度/遮挡高亮 | 契约有 face/edge 元数据 |
| **单位 / 精度** | 恒 mm | 无单位选择器（`PhysicalUnit` 支持 5 种长度单位但 UI 只用 mm）、无小数位设置、无角度显示、体积恒 `mm³` | `format.ts` 已备 |
| **撤销 / 重做** | 无 | 无 history、无 Ctrl+Z/Y、无编辑事务；源码 textarea 用浏览器原生撤销（与 store 不同步，破坏一致性） | ❌ |
| **协作 / AI** | 假按钮 | `AI Spatial Co-Pilot` 输入框**没有提交按钮/handler**（`SpatialChatBox.tsx:92-97`）；VLM 审计在 live 恒定"不支持"；`user_prompt_note` 硬编码 `"3D Laser Brush Selection"` | ❌ |
| **导出** | 4 键 | 无导出选项（AP203/AP242、单位、剖切）、无导出预览、无成功确认（只触发浏览器下载）、`part_name` 固定；`.SVG` 在 mock 必失败 | ✅ 后端 8 种 kind |
| **错误恢复** | header 一行 | 无 toast/通知中心、无重试按钮、无"复制错误"、无离线横幅、无后端配置入口；错误与状态共用同一行像素 | 部分 |
| **帮助 / 上手** | 无 | 无首次引导、无空状态、无术语解释、无示例文件、无快捷键帮助、无版本/关于对话框（版本号只出现在 `<title>`） | ❌ |
| **多文档 / 标签页** | 无 | 单文档单文件；关闭/新建/另存皆无 | ❌ |

---

## ③ UI/UX 缺陷（带 file:line）

> 编号规则：`IA`=信息架构、`UX`=可用性、`DS`=一致性/设计系统、`A11Y`=可访问性、`RWD`=响应式、`VP`=3D 视口、`HON`=数据诚实性、`PERF`=性能、`NET`=网络健壮性、`OFF`=离线交付。

### 3.1 信息架构（IA）

| ID | 缺陷 | 证据 | 影响 |
|---|---|---|---|
| IA-1 | **没有菜单栏/命令面板/工具条分区**。全部 13 个全局控件塞进一个 `<header>`，无分组标签、无层级、无搜索 | `App.tsx:95-191`（header 内 9 个按钮 + 2 个滑杆 + 1 个 select） | 用户无法发现功能；新增任一功能只能继续往 header 堆 |
| IA-2 | **特征树不存在**：`addFeature/updateFeature/removeFeature` 三个动作 0 个组件调用 | `cadStore.ts:343-382`；`grep -rl addFeature src/components` 无结果 | 不能增删改特征，只能改源码 |
| IA-3 | **导入能力全缺**：STEP/DXF/IGES 三条通道无入口、无拖拽区、无文件对话框 | 见 §1.5 表；`App.tsx` 无 `input[type=file]`（全仓 grep 无） | 无法打开既有零件，"替换 CATIA"叙事断裂 |
| IA-4 | **后端地址不可配置**：`setBackendUrl` 无调用点；端口写死 7878 | `cadStore.ts:396-402`；`config/runtime.ts:10` | 端口冲突/远程内核皆不可用 |
| IA-5 | **侧栏承载 3 个不相关面板纵向串联**：参数 / git diff / AI 聊天，无 tab、无折叠、无 resize | `App.tsx:200-204` | 信息密度失控；右栏不可调整宽度 |
| IA-6 | **"2D Sketch" 是假功能**：`sketchMode` 只把相机切到正上方 | `cadStore.ts:394`；`Viewport3D.tsx:127-130` | 按钮承诺画草图，实际只换视角 → 欺骗性交互 |
| IA-7 | **无零件/文档身份**：无文件名、无保存状态、无修改标记 | 全仓无 `document.title` 更新、无 filename 字段 | 用户不知道在编辑什么、有没有存 |
| IA-8 | **无状态栏**：光标坐标、选中计数、网格/单位、后端延迟、帧率均无处显示 | `App.tsx` 无 footer；`Viewport3D.tsx:446-450` 只有一行手势提示 | 工业 CAD 最基本的反馈层缺失 |

### 3.2 可用性（UX）

| ID | 缺陷 | 证据 | 影响 |
|---|---|---|---|
| UX-1 | **10–11px 小字共 21 处**，最小 10px，含关键数据（体积增量、行号、公差、字数统计） | `AutoParamPanel.tsx:16,40`；`ConstructiveTimeline.tsx:103,107,114`；`App.tsx:101,106,114`；`SpatialChatBox.tsx:28,34,40,54,65,87`；`Viewport3D.tsx:446,455,463`；`MockDataBadge.tsx:16`；`AstCodeEditor.tsx:16` | 高 DPI 下不可读；不符合 WCAG 最小可读性 |
| UX-2 | **纯英文 + 缩写术语无解释**：`Class-A Zebra`、`Ghost Booleans`、`4D Replay`、`HLR`、`ISO 10303-21 AP242 Exact B-Rep Kernel`、`PMI`、`Growth`、`Cut Z`、`@SpatialAnchor` | `App.tsx:102,130,141,152,155`；`ConstructiveTimeline.tsx:51,72`；`SpatialChatBox.tsx:36` | 目标用户（中文机械工程师）无法理解；无 i18n、无 glossary |
| UX-3 | **无 tooltip 体系**：全仓 7 处原生 `title=`（1s 延迟、不可样式化），其余按钮裸奔 | `title=` 仅 `App.tsx:113`、`ConstructiveTimeline.tsx:42,56`、`MockDataBadge.tsx:15`、`SpatialChatBox.tsx:27,76`、`Viewport3D.tsx:464` | 图标按钮（步进/删除/刷新）语义不明 |
| UX-4 | **无键盘快捷键**：0 个 `onKeyDown`，0 个全局 keymap | 全仓 grep `onKeyDown` 无结果 | 无法 Delete/ Esc / 方向键 / 视图热键，违背 CAD 肌肉记忆 |
| UX-5 | **无空状态**：live 模式连不上内核时，三栏全是空白盒子（0 params、0 特征、空视口只有网格+坐标轴） | `App.tsx:93-208` 无 empty 分支；`AutoParamPanel.tsx:21` `groups.map` 空即无内容；`ConstructiveTimeline.tsx:88-121` 空即空白 | 用户看到"坏掉的软件"，不知道该点 CONNECT BACKEND |
| UX-6 | **无 loading 骨架**：`pendingBackendSync` 有状态无消费者；evaluate/export 期间界面无任何反馈 | `cadStore.ts:452,465`；grep `pendingBackendSync` 仅 fixtures/测试 | 慢内核时用户重复点击 |
| UX-7 | **无 toast/通知**：错误只能挤在 header 一个 chip 里，与"后端状态"竞争同一视觉层级；无成功提示 | `App.tsx:110-118` | 导出成功=静默下载；导出失败=左上角一闪 |
| UX-8 | **无撤销/重做**：store 无 history；textarea 用浏览器原生 undo，与 store 的 `setSourceCode` 语义脱钩 | `cadStore.ts` 全文无 undo 栈 | 误操作不可恢复（尤其滑杆拖动） |
| UX-9 | **无单位显示策略**：`sectionCutZ` 的 `Cut Z` 只有数字 5–60，无单位、无范围提示 | `App.tsx:154-164` | 用户不知 5 是 mm 还是 % |
| UX-10 | **无测量**：无点/线/面测距、无角度、无半径/直径读数 | 全仓无 measure 相关代码 | 工业 CAD 核心功能缺失 |
| UX-11 | **无视图立方 / 无标准视图**：仅拖拽轨道 + 滚轮 | `Viewport3D.tsx:301-318,402-409` | 无法精确回到正视/俯视，无法判断当前朝向（仅有 `AxesHelper`） |
| UX-12 | **无显示样式切换**：着色/线框/隐藏线/透明/技术插图均无；"Class-A Zebra" 只是 `wireframe+metalness` | `Viewport3D.tsx:203-206` | 无法做曲面质量评估与装配检查 |
| UX-13 | **控件无"当前值"输入**：两个 range 滑杆（参数、Cut Z）不能用键盘/输入精确设值 | `AutoParamPanel.tsx:46-58`；`App.tsx:156-163` | 无法输入 `120.000mm` 这类精确值 |
| UX-14 | **导出无参数**：无格式选项、无单位、无 part name、无"导出中"、无成功确认 | `App.tsx:165-189`；`backendClient.ts:334-353` | 每次导出都叫 `AetherPart_stp.stp` |
| UX-15 | **提示词框是死输入**：`<textarea>` 有 state 无提交路径，也没有 form/button | `SpatialChatBox.tsx:92-97`（`prompt` 仅用于显示与 anchor chip 追加） | 用户输入后按回车无事发生 |
| UX-16 | **无确认对话框**：删除锚点单击即删 | `SpatialChatBox.tsx:74-80` | 误删不可撤销 |

### 3.3 一致性 / 设计系统（DS）

| ID | 缺陷 | 证据 |
|---|---|---|
| DS-1 | **`index.css` 只有 3 行 tailwind 指令**：无 CSS 变量、无 `@layer base`、无字体栈、无 focus 样式、无滚动条样式、无过渡时长 | `index.css:1-3` |
| DS-2 | **`tailwind.config.js` 是空 extend**：无 color/spacing/fontSize/radius/shadow token，无 darkMode 配置，无插件 | `tailwind.config.js:2-6` |
| DS-3 | **`class="dark"` 无效**：`darkMode` 未配置（默认 `media`），全仓 0 个 `dark:` 变体；深色是硬编码 `slate-*` | `index.html:2`；`grep -c "dark:" dist/assets/*.js` = 0 |
| DS-4 | **颜色散落 7 个色相、20+ 工具类**：slate(9 档) + cyan + emerald + rose + amber + indigo + 无中性语义映射；同一语义（危险/成功/信息）在不同面板用不同组合 | 统计：`bg-slate-800`×16、`text-slate-300`×12、`bg-slate-900`×10、`bg-slate-700`×8 …；`bg-emerald-600`/`bg-cyan-600`/`bg-indigo-600` 三个"主按钮"并存（`App.tsx:167`、`ConstructiveTimeline.tsx:48`、`SpatialChatBox.tsx:34`） |
| DS-5 | **字号无阶梯**：`text-[10px]/[11px]/xs/sm/base` 混用，`xs`(12px) 与 `[11px]` 并存同一行 | `App.tsx:97,101,124`；`ConstructiveTimeline.tsx:48,103` |
| DS-6 | **圆角无体系**：34 处裸 `rounded`（4px），无 `rounded-lg/xl` 分级；卡片与按钮同圆角 | `grep -c "rounded"` = 34 |
| DS-7 | **间距无节拍**：24 种不同 padding/gap 值混排（`p-2`/`p-2.5`/`p-3` 随意），无 4/8 栅格纪律 | 实测集合：`gap-1/1.5/2/2.5/3/4`、`p-1.5/2/2.5/3`、`px-1.5/2/2.5/3/4`、`py-0.5/1/1.5/2/2.5`（附录 A） |
| DS-8 | **字体族不统一**：数据用 `font-mono`（27 处），标题也用 `font-mono`，正文用默认 sans；中文回退未考虑（`dist` 内无字体文件，`prefers-color-scheme`/字体声明均为浏览器默认栈） | `index.html:8`（无 `font-sans` 定义）；实测 `font-mono` 出现 27 次；CSS 内 `prefers-color-scheme` = 0 |
| DS-9 | **无间距/密度随窗口变化的任何策略**（见 RWD） | — |
| DS-10 | **图标仅 lucide 一个来源但用法不一**：有的按钮带图标+文字（`App.tsx:140,151,169`），有的仅图标（`ConstructiveTimeline.tsx:44,58`），有的用字符符号 `↻`、`×`、`⚠`、`…` | `SpatialChatBox.tsx:30,79`；`App.tsx:113,116` |
| DS-11 | **按钮无状态体系**：hover 有、active/focus/disabled 全无；无 `disabled` 属性使用 | 全仓无 `disabled=` |

### 3.4 可访问性（A11Y）

| ID | 缺陷 | 证据 |
|---|---|---|
| A11Y-1 | **全仓仅 1 个 ARIA 属性**：`aria-label` on 参数滑杆 | `AutoParamPanel.tsx:48`；`grep -rn "aria-" src` 只有此 1 处 |
| A11Y-2 | **无 `role`/`aria-pressed`/`aria-live`/`aria-expanded`**：13 个 toggle/状态按钮对屏幕阅读器是普通 button | `App.tsx:122-153`、`:104-109` |
| A11Y-3 | **`focus:outline-none` 移除焦点环**且无替代 | `AstCodeEditor.tsx:25`；`SpatialChatBox.tsx:96`（仅 `focus:border-cyan-500`） |
| A11Y-4 | **无 `focus-visible` 样式**：构建产物 CSS 里只有 2 条 focus 工具类 | `dist/assets/index-BQiYSRel.css`：`focus\:border-cyan-500`、`focus\:outline-none` |
| A11Y-5 | **图标按钮无可访问名称**：步进/暂停/× 只有 `title` 或纯字符 | `ConstructiveTimeline.tsx:39-59`；`SpatialChatBox.tsx:74-80` |
| A11Y-6 | **表单无 label 关联**：两个滑杆、速度 select、提示词 textarea 皆无 `<label htmlFor>`、无 `aria-labelledby` | `App.tsx:156`；`ConstructiveTimeline.tsx:60-68`；`SpatialChatBox.tsx:92` |
| A11Y-7 | **键盘不可达 3D 视口**：pointer 事件独占，无 tabindex、无键盘拾取/导航 | `Viewport3D.tsx:413-419`（div 无 `tabIndex`） |
| A11Y-8 | **字号才是主要问题，对比度大部分达标**（实测 WCAG 比值）：`slate-400`/`slate-900` = 6.96、`slate-400`/`slate-800` = 5.71、`cyan-300`/`cyan-950` = 9.24 均过 AA；**唯一不达标**是提示词占位符 `placeholder-slate-500`(#64748b) on `slate-900` = **3.75:1 < 4.5**；但 10–11px 正文/数据不满足可读性要求（见 UX-1） | `SpatialChatBox.tsx:96`（3.75:1）；`AutoParamPanel.tsx:16`（10px + 6.96:1）；`ConstructiveTimeline.tsx:103`（10px） |
| A11Y-9 | **动态错误无 `aria-live`**：错误 chip 出现/消失无播报 | `App.tsx:110-118` |
| A11Y-10 | **无 `prefers-reduced-motion`**：`4D Replay` 40ms 连续动画 + 生长动画无降级 | `ConstructiveTimeline.tsx:19-33` |

### 3.5 响应式与窗口缩放（RWD）

| ID | 缺陷 | 证据 | 影响 |
|---|---|---|---|
| RWD-1 | **3D 画布不响应窗口尺寸变化**：`renderer.setSize` 只在挂载 effect 内执行一次；全仓无 `ResizeObserver`、无 `window.addEventListener('resize')`、无 `renderer.setPixelRatio` | `Viewport3D.tsx:149-164`（`clientWidth/clientHeight` 只取一次）；grep `ResizeObserver\|addEventListener\|setPixelRatio` 均无结果 | 缩放窗口后 canvas 尺寸错乱/拉伸/留黑边；高 DPI 下模糊 |
| RWD-2 | **固定 12 栅格 3/6/3，无断点**：全仓 0 个 `sm:/md:/lg:/xl:` 前缀、0 个 `@media` | `App.tsx:193-204` | <1280px 时右栏被压垮、header 控件溢出（`overflow-hidden` 直接裁掉） |
| RWD-3 | **面板不可调整**：无 splitter、无拖拽分隔条、无折叠 | `App.tsx:194-204` | 大屏无法给视口更多空间 |
| RWD-4 | **`h-screen w-screen overflow-hidden` 三层叠加**：任何内容超高即被裁切而非滚动 | `App.tsx:94`；`:193`；`:194-204`（仅右栏 `overflow-y-auto`） | header 在窄窗口下整体丢失（最后几个导出按钮不可达） |
| RWD-5 | **时间轴横向 `overflow-x-auto` 无滚动指示/无虚拟化**：特征多时仅一条细横条 | `ConstructiveTimeline.tsx:88` | 100 个特征时性能与可发现性崩塌 |

### 3.6 3D 视口交互完整度（VP）

| ID | 缺陷 | 证据 | 影响 |
|---|---|---|---|
| VP-1 | **每次 hover 都重建整个 WebGL 场景**：`hoveredFaceId` 在 effect 依赖里，而 effect 内 `new THREE.WebGLRenderer`、`new Scene`、重建几何、`dispose` | `Viewport3D.tsx:145-266`，依赖表 `:256-266`（含 `hoveredFaceId`、`selectedFaceIds`） | 鼠标移动即创建/销毁 WebGL 上下文 → 卡顿、上下文丢失、GPU 抖动（严重） |
| VP-2 | **hover 无 pre-highlight 呈现**：不改变被悬停面，只把**整个实体**材质换成青色 | `Viewport3D.tsx:194-208` | 用户看不出悬停的是哪个面 |
| VP-3 | **hover 无读数**：不显示面 ID、面积、法向、所属特征 | `Viewport3D.tsx:350-355` | 拾取无意义，无法做"按面编辑" |
| VP-4 | **点空白处会选中 `faces[0]`**（伪造选择）：raycast 未命中时回落第一个面 | `Viewport3D.tsx:284-294`（pick 内部回落）+ `:362-368`（click 再回落 `activeStep.faces[0]`） | 选择结果与用户动作不符，属**假阳性选择** |
| VP-5 | **激光笔无任何视觉反馈**：`brushPts` 状态累积但从未渲染成线条/点云 | `Viewport3D.tsx:76,301-326,370-399`（无 `brushPts` 消费方） | "Alt+Drag: Laser Brush" 不可见 |
| VP-6 | **锚点 ID 用 `length+1` 生成**：删除后重号 → 后端 409 | `Viewport3D.tsx:380-389` | 笔刷功能在删除一次后随机失败 |
| VP-7 | **相机无约束/无惯性/无 fit**：`radius` 硬编码 250、`target` 硬编码 (60,40,25)；无"缩放到适合"、无双击 fit、无平滑 | `Viewport3D.tsx:87-92`；`:402-409` | 换零件后模型可能完全在视口外 |
| VP-8 | **投影固定透视**：`PerspectiveCamera(42,...)`，无正交模式 | `Viewport3D.tsx:155` | 无法做工程检查视图 |
| VP-9 | **"Class-A Zebra" 名实不符**：`wireframe=true + metalness=0.9 + roughness=0.1`，不是条纹反射分析 | `Viewport3D.tsx:203-206` | 曲面质量评估功能是假的 |
| VP-10 | **裁剪只有 Z 向滑块**：`clipPlane` 硬编码法向 `(0,0,-1)`、范围 5–60 写死 | `Viewport3D.tsx:178`；`App.tsx:157-158` | 无法沿 X/Y 剖切、无法翻转、无法做剖面填充 |
| VP-11 | **边线渲染用 `LineBasicMaterial` 深色**（`0x0f172a` on near-black bg）：几乎不可见；无"轮廓线加粗"、无 `EdgesGeometry` 遮挡处理 | `Viewport3D.tsx:227-231` | 工业 CAD 的相切边/轮廓线表现缺失 |
| VP-12 | **无连续渲染循环**：仅在 `syncCamera()` 调用时 `renderer.render`，无 rAF | `Viewport3D.tsx:121-143` | 无悬停动画、无渐进式加载、无抗锯齿退化策略；且首帧依赖 effect 顺序 |
| VP-13 | **`pointerleave` 直接取消拖拽且无 pointer capture** | `Viewport3D.tsx:420-423` | 快速拖拽出边界即中断（无 `setPointerCapture`） |
| VP-14 | **无触摸/触控板手势**：无双指缩放、无 pinch、无 `touch-action` 设置 | `Viewport3D.tsx:411-424` | 平板/触控笔不可用 |
| VP-15 | **`<div>` 手搓 WebGL 容器用 `innerHTML=""` 清空** | `Viewport3D.tsx:163-164` | 与 React 生命周期竞争（StrictMode 双挂载已靠 cleanup 兜住，但脆弱） |

### 3.7 数据诚实性（HON）

| ID | 缺陷 | 证据 | 影响 |
|---|---|---|---|
| HON-1 | **`3D Git Volumetric Diff` 硬编码假体积**：非 mock 模式下也显示 `+ Added Rib: +4,200 mm³` | `Git3DDiffView.tsx:15`（字面量常量）；显示条件仅 `gitDiffMode`（`:6`），**无 `mockMode` 门禁** | 产线 UI 展示伪造工程数值，违反项目"诚实边界"原则 |
| HON-2 | **VLM 审计是空按钮**：live 模式恒定返回"not exposed"文本，却渲染成普通可用按钮 | `cadStore.ts:596-604`；`SpatialChatBox.tsx:32-37` | 按钮永远失败，应禁用并说明 |
| HON-3 | **`+4,200`/`- Removed Bore` 标签与数据不匹配** | `Git3DDiffView.tsx:15-18`（`active.volume_delta_mm3` 是当前步总体积增量，不是 "Removed Bore"） | 语义错误 |
| HON-4 | **`MOCK DATA` 是全产品唯一诚实标识**，但只覆盖 header 一处；mock 下的数值、导出、VLM 报告在别处无标记（导出文件名有 `MOCK_` 前缀，属好的做法） | `MockDataBadge.tsx:9-21`；`mockProvider.ts:357-384` | 截图外传时其余面板不可辨伪 |
| HON-5 | **`Active Line L{n}` 徽标来源不准**：`source_span.start_line` 来自 mock 正则（`start_col=1` 伪造） | `AstCodeEditor.tsx:15-19`；`mockProvider.ts:103-110` | 行号高亮是假的（无高亮，仅数字） |

### 3.8 性能（PERF）

| ID | 缺陷 | 证据 |
|---|---|---|
| PERF-1 | hover 级全场景重建（见 VP-1） | `Viewport3D.tsx:256-266` |
| PERF-2 | **源码每次按键 / 滑杆每个像素都 POST `/api/evaluate`**，无 debounce/节流/取消 | `cadStore.ts:304-307`；`:333-340` |
| PERF-3 | 全仓 0 个 `useMemo/useCallback/memo`，selector 粒度最粗（`useCadStore()` 整体订阅）→ 任一字段变更使全部 8 组件重渲染 | `grep useMemo\|memo(` 无结果；`App.tsx:13-32`、`Viewport3D.tsx:54-74` 均整对象解构 |
| PERF-4 | 时间轴 `setInterval(40ms)` 直接 setState（25fps 定时器驱动动画，非 rAF） | `ConstructiveTimeline.tsx:19-33` |
| PERF-5 | 单 chunk 738 KB（React+three+lucide 无 code splitting，无 lazy） | `dist/assets/index-B52g5LG4.js` = 737,977 B |
| PERF-6 | `geometry.computeVertexNormals()` 在已有法向时仍重算 | `Viewport3D.tsx:44-48` |

### 3.9 网络健壮性（NET）

| ID | 缺陷 | 证据 |
|---|---|---|
| NET-1 | 所有请求无超时；内核半死时 `syncing`/`meshLoading` 永久挂起 | `backendClient.ts:235-256` |
| NET-2 | 无重试/退避/离线检测；`navigator.onLine` 未使用 | 全仓无 |
| NET-3 | 无 `AbortController`：切步/卸载后旧请求仍写状态（mesh 靠 token 兜住，evaluate 没有） | `cadStore.ts:424-480` vs `:496-509` |
| NET-4 | `POST /api/evaluate` 无请求序号：慢响应可覆盖新结果 | `cadStore.ts:452-472` |
| NET-5 | 错误只保留最后一条字符串，无结构化错误（status/kind/path）、无"重试"动作 | `cadStore.ts:96-98`、`lastError: string` |

### 3.10 离线交付相关限制（OFF）

| ID | 限制 | 证据 | 对重构的约束 |
|---|---|---|---|
| OFF-1 | **`index.html` 禁止任何 `http://`/`https://` 字符串** | `crates/aether-app/tests/wp_i5_offline_ui.rs:329-332` | 不能引外链字体/CDN/文档链接；所有资源必须打进 `dist/` |
| OFF-2 | **入口文档必须含 `AETHER-CAD Industrial Workbench` 与 `id="root"`** | `ui.rs:148-160`（单测）、`wp_i5_offline_ui.rs:306-311` | 改 `<title>` 会**直接打挂 Rust 测试** |
| OFF-3 | **`dist/` 三文件字节被 SHA-256 钉死**：`prebuilt.integrity.sha256` ↔ `build.rs` 指纹 ↔ HTTP 字节 | `prebuilt.integrity.sha256:1-12`；`ui.rs:66-96`；`wp_i5_offline_ui.rs:167-213` | 任何 UI 改动都必须 `pnpm build` + 重生成 manifest + 重编 `aether-app`，否则 **build.rs 直接 fail** |
| OFF-4 | **单 chunk、无懒加载**：`build.rs` 只嵌入 `dist/**` 的静态文件，SPA 无路由回退（`ui.rs:120-140` 未知路径返回 None→JSON 404） | `ui.rs:120-140` | 不能用 history router（刷新 404）；只能用内存态或 hash 路由 |
| OFF-5 | **无字体资源**：`dist/` 无 `fonts/`；系统栈只有 `ui-sans-serif/system-ui`（Windows=Segoe UI） | `dist/assets/index-BQiYSRel.css` 头部；`dist/` 仅 3 文件 | **"macOS 设计语言"只能做视觉语言近似**（圆角/毛玻璃/间距/排版节拍），不能真用 SF Pro；需 system font stack 策略 |
| OFF-6 | **`lang="en"` 且无 i18n 运行时** | `index.html:2` | 做中文化必须新增 i18n 层（且不破坏 `5 params` 等文案断言，见 §4） |
| OFF-7 | **无 `Cache-Control`/`ETag`**：每次刷新全量重下 738 KB | `ui.rs:serve()` 返回 `(status, mime, body)`，无缓存头（server.rs 只加 CORS） | 大重构后可考虑加 immutable 头（需改 Rust） |
| OFF-8 | **无 CSP / 无 `X-Content-Type-Options`** | `grep Cache-Control\|Content-Security-Policy` in `crates/aether-app/src/*.rs` → 只有 CORS | 安全基线弱（非本轮重点，记录） |
| OFF-9 | **首屏无骨架，白屏直出**：`index.html` 只有空 `#root` | `index.html:9` | 738 KB JS 解析期间纯白屏（本地环回尚可） |

---

## ④ 测试契约清单

### 4.1 总览

| 文件 | 用例数 | 覆盖对象 |
|---|---|---|
| `src/workbench.test.ts` | 56 | mock provider gating、格式化、参数回写、store 状态机、live backend、空间锚点、`AutoParamPanel`、`MockDataBadge`、二进制网格 IPC、网格流式、HTTP 客户端 |
| `src/App.test.tsx` | 2 | 壳层装配（mock 模式零网络 / live 模式 health 探测） |
| 合计 | **58（全部通过，12.39s）** | 组件级只覆盖 2/8 组件；`Viewport3D` 被 `vi.mock` 成 `null`（`App.test.tsx:12`） |

### 4.2 UI 层被钉死的契约（重构时会红的部分）

| # | 断言 | 位置 | 类型 | 建议 |
|---|---|---|---|---|
| T1 | `data-testid="mock-data-badge"` 存在 | `App.test.tsx:36`、`workbench.test.ts:843` | testid | **保留**（产线诚实标识，重构必须留） |
| T2 | 该 badge `textContent === "MOCK DATA"` | `workbench.test.ts:844` | 文案 | 保留（如需中文，加 `MOCK DATA` 副标或改断言，需与 Rust 侧无关） |
| T3 | 该 badge `title` 含 `"fabricated"` | `workbench.test.ts:845` | 属性 | 可改写为 `aria-description`/tooltip 后同步改测试 |
| T4 | App 渲染含 `/MOCK MODE/` 文本 | `App.test.tsx:38` | 文案 | **改写建议**：改为断言 `data-testid="backend-status"` + `data-status="mock"`，文案自由 |
| T5 | App 渲染含 `/AETHER-CAD L6/` | `App.test.tsx:39` | 文案 | 保留标题字串（与 `ui.rs`/`wp_i5` 的 `AETHER-CAD Industrial Workbench` 属不同字符串，可改但建议保留品牌字样） |
| T6 | live 模式渲染含 `/LIVE KERNEL/` | `App.test.tsx:57` | 文案 | 同 T4 建议 |
| T7 | live 模式无 `mock-data-badge` | `App.test.tsx:52` | 结构 | 保留 |
| T8 | `AutoParamPanel` 内 `getAllByRole("slider")` 恰好 **5** | `workbench.test.ts:805` | 角色+数量 | **保留语义**（5 个参数=1 滑杆/参数）；若改数字输入框需同步改断言为 `spinbutton` |
| T9 | 文本 `"5 params"` | `:806` | 文案 | 可改（如 "5 个参数"）→ 必须同改测试 |
| T10 | 分组名 `"Valve Body"`/`"Main Bore (H7)"`/`"Finishing"` 可见 | `:807-809` | 文案 | 来自 mock 源码 `@param`，**建议保留**（否则要改 mock provider） |
| T11 | 数值 `"120.00 mm"`/`"24.00 mm"` 可见 | `:810-811` | 格式 | **保留**（`formatDimension` 2 位小数 + 空格 + mm 的格式是契约） |
| T12 | 公差 `"±0.021"` 可见 | `:812` | 格式 | 保留 |
| T13 | `data-testid="param-slider-body_length"` | `:813,820` | testid | **保留**（并按参数名推广为 `param-control-<name>` 更稳） |
| T14 | 改滑杆后文本 `"155.00 mm"` 可见 | `:830` | 行为+格式 | 保留 |
| T15 | 源码含 `"155.000mm"`（3 位小数） | `:826` | 语义 | 保留（`params.ts:PARAMETER_LITERAL_DECIMALS=3`） |
| T16 | 5 个参数名/跨度 | `:332-348` | 语义 | 保留 |
| T17 | `slider` 角色来自 `<input type=range>` | 隐含 | DOM | 保留 |

> 只在源码里存在、**测试未断言**的 testid（可自由重构）：`mock-data-loading`（`App.tsx:85`）、`anchors-sync-error`（`SpatialChatBox.tsx:53`）、`mesh-loading`（`Viewport3D.tsx:454`）、`mesh-fallback-warning`（`:462`）。

### 4.3 非 UI 层被钉死的契约（重构不应触碰）

| 组 | 用例区间 | 钉住的东西 |
|---|---|---|
| mock gating | `:181-254` | `VITE_USE_MOCK` 仅 `"1"` 生效；默认 store 空；mock 场景 = **4 步 / 5 参数**；步名 `valve_housing_base`→`main_servo_bore`→`bolt_circle_6xM6`→`top_edge_fillet`；`activeStepIndex=3` |
| 格式化 | `:260-329` | 单位后缀映射、mm↔cm/m/in 换算、`±`/非对称公差、体积/面积/百分比、`clamp`/`quantize` |
| 参数回写 | `:331-389` | 5 参数 + 公差解析、byte-span 替换、clamp、非对称公差保留、越界 span 抛错 |
| store 状态机 | `:391-556` | 改参数→几何重建 `geometryRevision+1`、`pendingBackendSync=false`；增/改/删特征与重编号；hover/选择/锚点；clamp；mock 零网络；`MOCK_` 导出；VLM 仅 mock 才给结果 |
| live backend | `:557-692` | 先 health 再 evaluate；失败不伪造几何；evaluate 替换 steps；失败保留 `lastError`；export 走 `/api/export/:kind`；导出失败不回落 mock |
| 空间锚点 | `:694-791` | POST 全字段、只接受服务端确认、409 不写本地、GET 幂等合并、mock 零网络、刷新失败不清空 |
| 网格 IPC | `:865-932` | 64 B 头布局、`AETHER_MESH_MAGIC`、零拷贝别名（`positions.buffer === packet`）、ghost、短包/坏 magic/截断抛 `BinaryMeshProtocolError` |
| 网格流式 | `:935-1045` | `GET /api/snapshot/:i/binary`、失败回落 JSON、二进制优先、mock 零网络、growth 不改原 buffer、资源恰好释放一次 |
| HTTP 面 | `:1047-1124` | health 身份、evaluate 归一化、HTTP 错误→`BackendError(status)`、传输错误包装、导出文件名与 content-type |

### 4.4 Rust 侧与 UI 交付强相关的测试（**改动 UI 必跑**）

| 测试 | 断言 | 位置 |
|---|---|---|
| `packaged_app_runs_offline` | 空 PATH 起二进制 → `/` 200 + 真实标题 + `id="root"` + **无 http(s)://** + 所有引用资源按 SHA-256 字节一致 + `/api/health` 仍 200 + 未知路径 404 | `crates/aether-app/tests/wp_i5_offline_ui.rs:286-392` |
| `ui_is_served_from_embedded_bytes_only` | 必须有 `index.html`/`.js`/`.css`；指纹自检；聚合指纹 64 hex | `:393-410` |
| `committed_dist_assets_match_the_build_time_fingerprints` | 提交的 `dist/` 字节 == 编译期指纹 | `:411-430` |
| `real_bundle_is_embedded_and_served_at_root` | 单测版同款断言 | `crates/aether-app/src/ui.rs:148-166` |
| `prebuilt-integrity.sh` | `sha256sum -c` 校验 manifest | `apps/workbench-ui/prebuilt-integrity.sh:20-38` |

### 4.5 建议的重构门禁（每阶段必过）

```bash
# 1) 类型 + 单测（实测 12.4s）
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
cd apps/workbench-ui && node ./node_modules/vitest/vitest.mjs run

# 2) 构建 + 重钉 bundle
node ./node_modules/typescript/bin/tsc --noEmit
node ./node_modules/vite/bin/vite.js build
bash ./prebuilt-integrity.sh --write   # 实测 sha256sum 在 MSYS 可用

# 3) Rust 侧交付链（若本机可编）
cargo test -p aether-app --test wp_i5_offline_ui
cargo test -p aether-app ui::
```

> 注意：`prebuilt-integrity.sh --write` 生成的行是 `sha256 sum  dist/...`（两空格），与现有 manifest **一致**；实测 `sha256sum -c` 可通过（当前 `dist/index.html` = `bd196728…`）。

---

## ⑤ 重构建议架构

### 5.1 目标目录结构（文件级）

```
apps/workbench-ui/src/
├── main.tsx                      # 保留，加 <AppProviders>（ErrorBoundary + Toast + Shortcuts + I18n）
├── App.tsx                       # 重写：只做布局编排 + 路由，不含业务
├── styles/
│   ├── tokens.css                # 设计 token（CSS 变量：色/间距/字号/圆角/阴影/动效时长）
│   ├── base.css                  # @layer base：字体栈、focus-visible、滚动条、selection、reduced-motion
│   └── tailwind.css              # 原 index.css：@import tokens + @tailwind
├── design/
│   ├── tokens.ts                 # TS 侧 token（供 three.js 材质/画布用，与 CSS 单一真源）
│   ├── theme.ts                  # 主题切换（深色/浅色）provider
│   └── primitives/               # 通用控件库（见 5.3）
│       ├── Button.tsx  IconButton.tsx  ToggleButton.tsx
│       ├── Menu.tsx  MenuBar.tsx  ContextMenu.tsx
│       ├── CommandPalette.tsx     # ⌘K / Ctrl+K
│       ├── Panel.tsx  SplitPane.tsx  ResizablePanel.tsx  CollapsibleSection.tsx
│       ├── Field.tsx  NumberInput.tsx  SliderField.tsx  Select.tsx  Checkbox.tsx
│       ├── Tooltip.tsx  Popover.tsx  Dialog.tsx  ConfirmDialog.tsx
│       ├── Tabs.tsx  Badge.tsx  StatusPill.tsx  Kbd.tsx
│       ├── Toast.tsx (ToastViewport + useToast)
│       ├── Skeleton.tsx  EmptyState.tsx  ErrorState.tsx  Spinner.tsx
│       └── Table.tsx  VirtualList.tsx
├── layout/
│   ├── AppShell.tsx              # header + 左/中/右下 + 状态栏（可折叠）
│   ├── TitleBar.tsx              # 品牌、文档名、保存状态、后端状态、窗口控件区
│   ├── MenuBar.tsx               # 文件/编辑/视图/插入/工具/帮助
│   ├── StatusBar.tsx             # 坐标、单位、选中计数、网格、内核延迟、revision
│   └── panels/                   # 面板注册表（可停靠的雏形）
├── features/
│   ├── viewport/                 # 3D 交互层（见 5.3）
│   │   ├── Viewport3D.tsx        # 只挂载 canvas
│   │   ├── engine/
│   │   │   ├── SceneManager.ts   # 单例场景/渲染器/rAF 循环/尺寸与 DPR
│   │   │   ├── CameraController.ts # orbit/pan/zoom/fit/标准视图/正交切换
│   │   │   ├── Picker.ts         # raycast + pre-highlight + 选择集 + 边/面过滤
│   │   │   ├── Materials.ts      # 着色/线框/隐藏线/透明/剖面材质
│   │   │   ├── Clipping.ts       # 任意轴剖切 + 翻转 + 填充
│   │   │   ├── Overlays.ts       # 测量标注/尺寸/锚点/笔刷轨迹（CSS2D/Line2）
│   │   │   └── ToolRegistry.ts   # 当前工具（选择/测量/剖切/笔刷）
│   │   ├── ViewportOverlay.tsx   # HUD：视图立方、坐标轴、手势提示、加载/回落状态
│   │   └── ViewCube.tsx
│   ├── inspector/                # 选择 → 属性面板（面/边/特征元数据）
│   ├── params/                   # 参数树/表/设计表
│   ├── features-tree/            # 特征树（增删改）
│   ├── timeline/                 # 4D 回放（rAF 驱动）
│   ├── code/                     # 源码编辑器（行号/高亮/诊断/span 联动）
│   ├── import-export/            # 导入导出（含 drawing/stl/hlr）
│   ├── measure/                  # 测量工具
│   ├── anchors/                  # @SpatialAnchor + Co-Pilot（真的有提交通道）
│   └── diagnostics/              # 内核/网络/协议错误面板
├── store/
│   ├── cadStore.ts               # 拆分（见 5.2）
│   ├── slices/
│   │   ├── documentSlice.ts      # sourceCode/parameters/steps/revision/dirty
│   │   ├── selectionSlice.ts     # hover/select/active tool
│   │   ├── viewportSlice.ts      # 相机/显示样式/剖切/单位
│   │   ├── timelineSlice.ts      # growth/playback
│   │   ├── backendSlice.ts       # status/url/latency/lastError(set)
│   │   └── anchorsSlice.ts
│   ├── history.ts                # undo/redo（命令式事务，包裹 documentSlice）
│   └── selectors.ts              # 细粒度选择器（避免整对象订阅）
├── api/
│   ├── backendClient.ts          # 保留协议层，加 timeout/AbortSignal/重试/请求序号
│   ├── endpoints.ts              # 新增：import/scan/drawing/mcp 的调用
│   └── errors.ts                 # 结构化错误（kind/status/path/retryable）
├── lib/                          # format.ts / params.ts / meshSource.ts / semanticSelector.ts（基本保留）
├── i18n/
│   ├── index.ts                  # t() + 语言切换（zh-CN 默认，en 兜底）
│   ├── zh-CN.ts  en.ts
│   └── glossary.ts               # 术语表（Zebra/H LR/PMI/Ghost…）+ 联动 Tooltip
├── shortcuts/
│   ├── registry.ts               # 声明式 keymap（含 platform 修饰键）
│   └── useShortcuts.ts
└── providers/                    # 保留：mock provider + stub（路径不动！见 R-1）
```

### 5.2 现有组件处置清单

| 组件 | 处置 | 理由 |
|---|---|---|
| `App.tsx` | **重写** | 212 行壳层塞满全局控件；拆成 `AppShell/TitleBar/MenuBar/StatusBar` + 面板编排 |
| `Viewport3D.tsx` | **重写**（保留 `meshSource.ts` 语义） | 471 行手写引擎有四类根因缺陷（VP-1/4/5/7/10/12）；必须引入 SceneManager/rAF/pointer capture/DPR |
| `AstCodeEditor.tsx` | **重写** | 裸 textarea；需行号、语法高亮、诊断、span↔3D 联动；或评估引入轻量编辑器（离线可控体积） |
| `AutoParamPanel.tsx` | **重写** | 滑杆 only；需 NumberInput+单位+默认值+搜索+设计表入口；保留 `param-slider-*` testid |
| `ConstructiveTimeline.tsx` | **重写** | setInterval 25fps；改 rAF + 虚拟化 + 键盘步进 |
| `SpatialChatBox.tsx` | **重写** | 死输入框 + 假 VLM 按钮；拆成 `AnchorsPanel` + `CopilotPanel`（若后端无通道则**不渲染**） |
| `Git3DDiffView.tsx` | **删除后重做** | 当前是硬编码假数据（HON-1）；在没有真实 diff API 前应整块移除 |
| `MockDataBadge.tsx` | **保留**（样式升级，testid/文案不动） | 产线诚实标识，有测试钉死 |
| `lib/format.ts` | **保留 + 修剪** | 7 个导出无人用（`formatArea/formatPercent/isLengthUnit/toMillimeters/quantize/formatNumber`）；保留并接入测量/状态栏 |
| `lib/meshSource.ts` | **保留**（几乎不动） | 双路网格 + 资源释放是当前最扎实的部分 |
| `lib/params.ts` | **保留** | byte-span 回写契约稳定 |
| `lib/semanticSelector.ts` | **保留** | 真实逻辑 |
| `types/contracts.ts` | **保留 + 扩展** | 增加相机/工具/单位/文档状态类型（不要改动已有字段名） |
| `providers/*` | **保留（路径/导出签名不动）** | `vite.config.ts:20` 的别名正则与 `.stub.ts` 必须一一对应 |

### 5.3 必须新增的模块

| 模块 | 内容 | 解决的缺陷 |
|---|---|---|
| **设计 token 层** | `tokens.css`（CSS 变量）+ `design/tokens.ts`（three.js 共享色板）；语义色 `surface/raised/border/text-primary/secondary/disabled/accent/danger/success/warning`；字号阶梯 `11/12/13/15/17/20px` 收敛为 6 档；间距 4 的倍数；半径 3 档；动效 120/200ms | DS-1…DS-8, UX-1 |
| **图标层** | 统一 lucide 封装 + 尺寸 token + `IconButton`（必填 `aria-label`）；禁止字符符号 `↻ × ⚠` | DS-10, A11Y-5 |
| **通用控件库** | 见 5.1 `design/primitives/`（约 30 个文件）；所有按钮/输入/菜单/对话框/工具提示单一入口 | UX-3/7/13, A11Y-2/4/6, DS-11 |
| **视口交互层** | `engine/SceneManager`（单 rAF、单 WebGL 上下文、ResizeObserver + DPR、按需 region render）+ `CameraController`（orbit/pan/zoom/fit/标准视图/正交）+ `Picker`（pre-highlight、选择集、边/面/顶点过滤、框选）+ `ToolRegistry` | VP-1…VP-14, RWD-1, PERF-1 |
| **覆盖层体系** | CSS2DRenderer / Line2 / Points 用于测量标注、笔刷轨迹、锚点标记、尺寸引线 | VP-5, UX-10 |
| **快捷键层** | 声明式 registry（`Ctrl/⌘+Z/Y`、`F` fit、`1..7` 标准视图、`Esc` 取消、`Delete` 删除、`Space` 播放、`K` 命令面板）+ `Kbd` 展示 + 帮助对话框 | UX-4 |
| **i18n 层** | `t()` + zh-CN/en 词条 + 术语表；HTML `lang` 需随之切换（注意 OFF-6 与 OFF-1） | UX-2, OFF-6 |
| **通知层** | `ToastViewport` + `useToast` + 错误中心（可展开历史、复制、重试） | UX-7, NET-1/5 |
| **状态反馈层** | `Skeleton` / `EmptyState` / `ErrorState` / 全局离线横幅 + `pendingBackendSync` 接线 | UX-5/6, RWD-4 |
| **命令层** | `CommandPalette`（Ctrl+K）+ 菜单栏；命令注册表与快捷键共用同一 `Command` 描述 | IA-1 |
| **历史层** | `history.ts`：对 document slice 做快照/逆操作；滑杆拖动合并为一笔事务 | UX-8 |
| **面板系统** | `Panel/SplitPane/ResizablePanel` + 面板注册表（先做左右宽度可拖，再做 tab/浮动） | IA-5, RWD-3 |
| **后端增强** | `AbortSignal.timeout()`、evaluate 请求序号、错误结构化、`/api/import/*`、`/api/scan`、`/api/drawing/*`、`/api/mcp` 客户端 | NET-1…5, IA-3, §2 IA |
| **文档状态层** | `document: { name, dirty, savedAt }` + `document.title` 同步 + 新建/另存 | IA-7 |

### 5.4 建议落地顺序（按风险/收益）

| 阶段 | 内容 | 产出验证 |
|---|---|---|
| P0（不动 Rust） | token 层 + base.css + 通用控件库 + i18n 骨架 + Toast/Empty/Skeleton + 状态栏 | 58 测试全绿；`vitest` + `tsc --noEmit` |
| P1 | 视口重写（SceneManager/rAF/ResizeObserver/DPR/相机/视图立方/标准视图）；picker pre-highlight；删除假 Git3D diff | 目视 + 新视口单测（jsdom 下把 engine mock 掉，测命令层） |
| P2 | 面板系统（可拖宽/可折叠/tab）+ 布局重排（菜单栏/状态栏）+ 快捷键 + 命令面板 | 新增 UI 测试断言 `data-testid="menubar"/"statusbar"` |
| P3 | 参数面板改 NumberInput + 单位 + 设计表入口；特征树 CRUD 接线（`addFeature/removeFeature`） | store 测试仍绿 + 新交互测试 |
| P4 | 后端能力接入（import/scan/drawing/export stl+hlr）+ 错误中心 + 撤销重做 | 新增 client 测试（fetch mock） |
| P5 | 打包链：`pnpm build` → `prebuilt-integrity.sh --write` → `cargo test -p aether-app --test wp_i5_offline_ui` | 交付链全绿 |

> 建议 **P0/P1 先做**：现状最大的两个"不可用"根因是「设计系统为零」和「视口每 hover 重建 + 不响应缩放」，其余功能均建立在这两者之上。

---

## ⑥ 风险与不确定项

| ID | 风险/不确定 | 证据 | 影响 | 缓解 |
|---|---|---|---|---|
| R-1 | **mock provider 路径被构建别名硬绑定**：`vite.config.ts:20` 的正则精确匹配 `../providers/aerospaceValveMockProvider`；`.stub.ts` 必须与真实 provider 导出签名一致（`BinaryMeshHeader` 甚至重复定义了一份） | `vite.config.ts:15-31`；`aerospaceValveMockProvider.stub.ts:22-73` | 移动/改名 provider 会**静默失去产线剥离保证**（假数据被打进生产包） | 不改路径；重构外围；如需迁移，同步改别名+stub 并新增"产线包不含 MOCK 字符串"测试 |
| R-2 | **任何 UI 改动都会打挂 Rust 构建**（除非重钉 manifest）：`build.rs` 在建编译期比对 `prebuilt.integrity.sha256` | `crates/aether-app/build.rs` + `prebuilt.integrity.sh` | 迭代成本高，需每轮 `pnpm build` + `--write` + 重编 | 在 CI/脚本里串成一条命令；本轮调研已实测 `sha256sum` 可用 |
| R-3 | **`index.html` 禁止外链 + 无字体资源** → "macOS 设计语言"只能是**近似**（系统字体栈、圆角、玻璃质感、间距节拍、留白），无法用 SF Pro/Inter 真字体 | OFF-1、OFF-5；`dist/` 无字体文件 | 视觉方案若依赖外部字体将无法交付 | 设计规范必须给"系统字体栈回退表"；如需真字体必须把 woff2 打进 `dist/`（会增大包体并需改 manifest） |
| R-4 | **单 chunk 738 KB 无 code splitting**；且 `build.rs` 只嵌 `dist/**` 静态文件、无 SPA 回退（未知路径 404） | `ui.rs:120-140`；`dist/assets/*.js` | 引入路由/懒加载会产生多 chunk（可行，但刷新非入口路径 404）→ 只能 hash 路由或纯内存态；包体继续增长 | 优先做"面板/tab 内存态"，不做 URL 路由；拆分时保持单 entry |
| R-5 | **Rust 侧 5 个测试与 UI 文案强耦合**（标题、`id="root"`、无 http 前缀） | `ui.rs:148-166`；`wp_i5_offline_ui.rs:306-332` | 改标题即红 | 保持 `<title>AETHER-CAD Industrial Workbench…`（可追加，不要删除该子串） |
| R-6 | **未编 Rust、未在真实浏览器跑视口**：本轮只做静态审计 + vitest（jsdom 无 WebGL，`App.test.tsx:12` 把视口 mock 掉） | 本轮命令记录 | VP 类缺陷（DPR/上下文丢失/性能）缺运行时证据，只有代码推断 | 建议下一路在 Edge `--app=` 窗口用真实 GPU 复测 VP-1（hover 时 `webglcontextlost` 计数） |
| R-7 | **`feature_name`/`op_kind`/`source_span` 在 mock 里是伪造的**（`start_col=1`、`start_byte=0`），真实内核契约未在 UI 侧验证 | `mockProvider.ts:103-110,132-160` | 若重构"源码↔3D 联动"依赖 span，mock 下永远对不齐 | 以 Rust `aether_inspect_ast_and_params` 的 span 为准；mock 只测结构 |
| R-8 | **`/api/mcp` 的 8 个工具无前端封装**，其中 `aether_apply_code_patch` 是唯一"AI 改代码"通道；是否本轮启用未定 | `server.rs:529`；工具名 grep | 影响"AI Co-Pilot"是否重写还是删除 | 需产品决策：本轮要么接 `/api/mcp`，要么明确删除 Co-Pilot 面板 |
| R-9 | **无 macOS/Windows 目标平台定义**：现在是"浏览器 `--app=` 窗口"（Windows/Edge），非真原生；macOS 设计语言与窗口控件（红绿灯）语义无宿主承载 | `apps/desktop-shell/README.md:53-59` | 纯 CSS 伪装窗口控件可能被用户视为"假桌面应用" | 建议不自绘窗口按钮；用统一的"无边框顶部条 + 品牌/文档/状态"，把交通灯留给宿主的可能性待决策 |
| R-10 | **i18n 与测试文案冲突面**：`5 params`/`Valve Body`/`±0.021`/`MOCK MODE`/`LIVE KERNEL` 被断言 | §4.2 T2/T4/T6/T9/T10 | 中文化会红 6 条以上 | 同批提交"测试改写"（改为 testid/属性断言），并把断言与文案解耦 |
| R-11 | **未量化视口重建代价**：hover 重建 = 每 mousemove 一次 `new WebGLRenderer()`（浏览器上下文上限通常 16），推断会快速触发上下文丢失，但未实测 | `Viewport3D.tsx:145-266` | 若实测更严重，P1 优先级需再提前 | P1 前先做 5 分钟实验：真实页面 hover 20 次看 console 是否 `WebGL context lost` |
| R-12 | **状态字段 `geometryRevision`/`pendingBackendSync` 无消费者**（但被测试断言） | §1.3 | 重构删字段会红测试；保留又无意义 | 保留字段、在 UI 上接线（revision→骨架 key，pending→进度条），一举两得 |

---

## 附录 A：量化速览

| 指标 | 数值 |
|---|---|
| 产品代码行 | 3152（含 mock 393） |
| 组件数 / 有组件测试的组件数 | 8 / **2** |
| store 字段 / 动作 | 29 / 27 |
| 动作无 UI 调用者 | 4（`addFeature`、`updateFeature`、`removeFeature`、`setBackendUrl`） |
| 状态字段无消费者 | 2（`pendingBackendSync`、`geometryRevision`） |
| 全仓 `aria-*` | **1** |
| `onKeyDown` / 快捷键 | 0 / 0 |
| 响应式断点（`sm:/md:/lg:`） | **0** |
| `ResizeObserver` / `resize` 监听 / `setPixelRatio` | 0 / 0 / 0 |
| `useMemo` / `useCallback` / `memo` | 0 / 0 / 0 |
| 10–11px 文本引用 | **21** |
| 自定义 CSS 行数 | **0**（全部 Tailwind 工具类） |
| Tailwind theme extend 项 | **0** |
| 色相数（散落） | 7（slate/cyan/emerald/rose/amber/indigo + white） |
| 裸 `rounded` | 34 |
| 后端 HTTP 路由被使用 / 已暴露 | 7 / 14 |
| 前端客户端方法 | 7 |
| 单 chunk 大小 | 737,977 B JS + 13,826 B CSS |
| 测试 | 58（12.39 s） |

## 附录 B：审计复现命令

```bash
git -C /g/newcad log --oneline -1                      # 7a9e579
find apps/workbench-ui/src -type f | xargs wc -l       # 4335 total
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
cd /g/newcad/apps/workbench-ui && node ./node_modules/vitest/vitest.mjs run
```

## 附录 C：本报告未覆盖（交给其他路）

- 具体视觉规范（配色/字号/圆角/间距/图标尺寸/动效曲线）→ 设计规范路
- 3D 交互的手势参数与工业 CAD 交互范式选型（SolidWorks/CATIA/Onshape 对标）→ 交互设计路
- 微前端/原生外壳（Tauri）可行性 → 交付架构路（本文仅记录现状约束 OFF-1…OFF-9）
