# WP-G3 · 3D 视口引擎重写 — 交付报告

- 工作包：**WP-G3（视口引擎）**
- 执行者：`wp-g3` 子代理
- 日期：2026-12-08（Asia/Shanghai）
- 写域：`apps/workbench-ui/src/features/viewport/**`、`src/store/viewportStore.ts`、`src/lib/viewportMath.ts`（新增）、`docs/evidence/gui_waves/WP-G3/**`
- 依赖：WP-G0 设计真源（`design/tokens.ts`、`styles/tokens.css`、`components/primitives/**`）
- 基线：`master@184e59e`（G0 产出尚未提交，工作树并行）
- 门禁日志：`docs/evidence/gui_waves/WP-G3/logs/`（`tsc.log`、`vitest-full.log`、`vitest-wp-g3.log`、`inventory.txt`）

---

## 0. 结论摘要

| 判据 | WP-G3 结果 | 证据 |
|---|---|---|
| 类型 | **WP-G3 全部路径 0 错**（全仓仅剩 4 条 G4 在飞测试文件错误，见 §9） | `logs/tsc.log` |
| 单测 | **15 个文件 / 101 条全部通过**（新增 101 条，超过 ≥12 要求；既有 58 条不受影响） | `logs/vitest-wp-g3.log` |
| 单一 WebGL 上下文 | **是**：`RendererFactory` 在 hover / 选择 / 显示样式 / 剖切 / 投影 / 窗口缩放全路径恒为 1 次（有专门回归断言） | `ViewportEngine.test.ts` |
| 按需渲染 | 静止场景 0 帧（dirty + 帧监听返回 `true` 才续帧） | `SceneManager.test.ts` |
| DPR / 缩放 | `setPixelRatio(min(dpr, 2))`；`ResizeObserver`（jsdom 回退 window resize） | `SceneManager.ts`、测试 |
| 泄漏 | `dispose()` 幂等，geometry/material/renderer/observer/rAF 全部释放；可重复创建销毁 | `SceneManager.test.ts`、`ViewportEngine.test.ts` |
| 渲染循环 setState | **无**；HUD 数据由 rAF 产出、250ms 采样写 store | `Viewport3D.tsx` |
| 诚实性 | H2/H3/H4/H9/H13/H14/H17 全部显式标注（见 §6） | 文案 + 测试 |
| jsdom 降级 | 无 WebGL 时渲染占位并继续挂 HUD，不抛错 | `Viewport3D.test.tsx` |

新增生产代码 **~3.8k 行**，测试/替身 **~1.4k 行**（`logs/inventory.txt`，含注释共 9,006 行）。

---

## 1. 架构与文件清单

### 1.1 分层（依赖方向单向）

```
React 层（仅挂载 / 桥接 / HUD）
  Viewport3D.tsx ──► ViewportHUD.tsx ──► ViewCube.tsx / Triad
        │                  │
        │                  └─ useViewportStore（zustand，chrome 状态）
        │
        ├─ 只读订阅 useCadStore（mesh / selection / sectionCutZ / anchors）
        │     用细粒度 selector + 命令式 subscribe，hover 不重渲染组件
        │
        ▼
命令层（G2 接线点）
  viewportCommands.ts  ──  matchViewportKey / contextMenuItems / viewportCommands
  hostAdapter.ts       ──  createViewportHostApi / createViewportHostFilterApi
        │
        ▼
引擎（纯 TS，无 React）
  ViewportEngine.ts ── 组合下面全部；持有当前 mesh 代际
    ├─ sharedSceneManager.ts  单例获取/释放（引用计数）
    ├─ SceneManager.ts        renderer + scene + 单 rAF + ResizeObserver + DPR + dispose
    ├─ CameraController.ts    orbit/pan/缩放锚定/fit/标准视图/正交/180ms 过渡/序列化
    ├─ Picker.ts              raycast 面/边（容差）/框选/面心缓存
    ├─ Materials.ts           四档显示样式 + hover/selection/ghost + 面/边子集几何
    ├─ Clipping.ts            任意轴可视裁剪（近似）+ 翻转 + 材质挂接
    ├─ Overlays.ts            DOM/SVG 测量引线+标签、锚点标记
    └─ ToolRegistry.ts        select | measure | section（光标/提示/Esc）
        │
        ▼
  lib/viewportMath.ts  纯数学（球坐标/基/拟合/锚定缩放/投影/测量/视图匹配）
```

关键点：**渲染器只可能由 `SceneManager` 经 `RendererFactory` 创建**；`ViewportEngine`/React 层没有任何 `new WebGLRenderer` 调用点（可 `grep` 验证）。

### 1.2 文件清单（全部新增，未改动任何既有文件）

| 文件 | 行数 | 说明 |
|---|---|---|
| `src/lib/viewportMath.ts` | 386 | Z-up 球坐标、fit、锚定缩放、投影、测量、标准视图匹配（纯函数） |
| `src/features/viewport/types.ts` | 345 | 域类型/常量/文案（四档样式、Section、命令 id、ContextMenu、诚实文案） |
| `src/features/viewport/engine/types.ts` | 99 | `RendererLike` / `RendererFactory` / `FrameScheduler` 注入缝 |
| `src/features/viewport/engine/SceneManager.ts` | 536 | 单 renderer/scene/rAF/ResizeObserver/DPR/主题/contextLost/dispose |
| `src/features/viewport/engine/sharedSceneManager.ts` | 85 | 进程级单例 + 引用计数 + 渲染器创建计数探针 |
| `src/features/viewport/engine/CameraController.ts` | 500 | 透视/正交、orbit/pan/光标锚定 zoom、fit、1..7 视图、180ms 过渡、序列化 |
| `src/features/viewport/engine/Picker.ts` | 360 | 面/边/框选、面心、像素容差、VP-4 修复（miss 返回 null） |
| `src/features/viewport/engine/Materials.ts` | 337 | 四档样式映射、token 派生色、hover/selection/ghost、子集几何、EdgesGeometry 兜底 |
| `src/features/viewport/engine/Clipping.ts` | 176 | 平面符号约定（r170 裁剪着色器推导）、轴/翻转、材质挂接、免责文案 |
| `src/features/viewport/engine/Overlays.ts` | 226 | 测量引线/标签/锚点标记，逐帧投影（DOM 节点复用） |
| `src/features/viewport/engine/ToolRegistry.ts` | 110 | 三工具、光标、提示、Esc |
| `src/features/viewport/engine/ViewportEngine.ts` | 1365 | 编排器：mesh 代际/高亮/输入/测量/框选/剖切拖动/首帧 fit/dispose |
| `src/features/viewport/viewCubeMath.ts` | 202 | ViewCube 正交投影（面/角/triad）纯函数 |
| `src/features/viewport/viewportCommands.ts` | 394 | 命令表（id/title/keys/run）、键盘映射、右键菜单描述 |
| `src/features/viewport/hostAdapter.ts` | 153 | G2 `ViewportCommandApi`/`FilterCommandApi` 适配（风格词表双向映射） |
| `src/features/viewport/ViewCube.tsx` | 176 | SVG 6 面 + 8 角按钮，点击/键盘对齐视图 |
| `src/features/viewport/ViewportHUD.tsx` | 502 | 四角 chrome：视图标签/工具提示/ViewCube/工具条/剖切面板/性能 HUD/triad/警告 |
| `src/features/viewport/Viewport3D.tsx` | 678 | React 挂载、cadStore 桥接、采样、主键、右键菜单、空/错/降级三态 |
| `src/features/viewport/{index,engine/index}.ts` | 136 | 两个 barrel（外壳/G2 的单一导入面） |
| `src/store/viewportStore.ts` | 299 | viewport chrome 状态（§5 契约） |
| 测试 + 替身（15 文件） | ~1,300 | 见 §4 |

> 旧 `src/components/Viewport3D.tsx` **未删除、未修改**（Lead 在 W4 集成时切换/删除；git 可回滚）。

---

## 2. 四类根因逐条修复（审计 VP 表）

| 缺陷 | 现状（旧实现） | WP-G3 修复 | 证据（测试/代码） |
|---|---|---|---|
| **VP-1 每次 hover 重建 WebGL 场景** | `hoveredFaceId` 在 effect 依赖里，effect 内 `new WebGLRenderer` + 重建几何 + dispose | `SceneManager` 单例 + 注入 `RendererFactory`；hover 只重建 **1 个面**的高亮子集几何与共享材质；`ViewportEngine.setMesh` 按 source/growth/ghost 引用去重（hover/selection 不触发 mesh 重建） | `ViewportEngine.test.ts > keeps RendererFactory calls at exactly 1 across hover/selection/style/section/projection/resize`；`factory` 断言 1 次 |
| **VP-4 点空白伪造选中 faces[0]** | raycast miss 回落 `activeStep.faces[0]` | `Picker.pickFace` miss 返回 `null`；engine 点空白 → `onClearSelection`（清空） | `Picker.test.ts > returns null on a miss`；`ViewportEngine` click 分支 |
| **VP-5 激光笔无反馈** | `brushPts` 只累积不渲染 | 删除"激光笔"假交互；测量笔划/引线由 `Overlays` 真实渲染（SVG 线段 + 标签）；锚点以只读标记显示 | `Overlays.test.ts`；`ViewportEngine.test.ts > renders measurement annotations` |
| **VP-7 相机无 fit、硬编码 target/radius** | `radius=250 / target=(60,40,25)` 固定 | `CameraController.fit(Box3)` 用包围球 + fov/aspect 双轴拟合 + 1.2 padding；首次载入 mesh 自动 fit；`F`/双击/菜单可复 fit；相机状态可序列化恢复 | `CameraController.test.ts > fits a bounding box with padding (8 corners inside frustum)`、`serialises and restores` |
| **VP-10 只有 Z 向硬编码裁剪** | `Plane(0,0,-1,50)`、滑杆 5–60 写死 | `ClippingController` 任意轴 x/y/z + `flipped` + 深度由 HUD 滑杆（按当前步 bbox 自适应范围）驱动；平面对象就地变更（无需重编译着色器） | `Clipping.test.ts`（符号/翻转/轴/材质挂接/免责文案） |
| **VP-12 无 rAF 循环** | 只在 `syncCamera()` 里 render | `SceneManager` 单 rAF **按需调度**：`invalidate()` → 一帧；帧监听返回 `true` 才续帧（相机动画）；静止 0 帧 | `SceneManager.test.ts > renders only when invalidated`、`keeps scheduling only while a frame listener asks for more` |
| 附：VP-2/3/11/13/14 | 整实体换色、无读数、深色线不可见、pointerleave 断拖、无触摸 | 面级 hover 覆盖层（青色半透明，不改整体色相）；边线用 token 派生色 + 内核 `edge_polylines`（缺失时 `EdgesGeometry` 兜底）；`setPointerCapture` + 拖拽位移阈值；`touch-action:none` + wheel 光标锚定 | `Materials.test.ts`、`Picker.test.ts`、`ViewportEngine` 输入处理 |
| 附：VP-8 固定透视 | `PerspectiveCamera(42)` | 透视/正交共用同一球坐标（正交半高 = `radius·tan(fov/2)`，切换保视感） | `CameraController.test.ts > switches projection without losing the orbit state` |
| 附：VP-9 Zebra 名实不符 | wireframe+高光冒充 Class-A | 改名「线框」；旧 `showZebraStripes` 映射为 wireframe 并输出显式警告（H2） | `Materials.test.ts > renames the legacy Class-A Zebra flag…` |
| 附：PERF-6 | 已有法向仍 `computeVertexNormals` | 仅当法向缺失/长度不符才重算 | `ViewportEngine.buildSolidGeometry` |

---

## 3. 引擎 API 契约（供 G1/G2/G4/G5 使用）

### 3.1 `ViewportEngine`（`features/viewport/engine/ViewportEngine.ts`）

```ts
new ViewportEngine({
  container: HTMLElement,
  rendererFactory?: RendererFactory,   // 测试/未来 WebGPU 注入缝
  scheduler?: FrameScheduler,          // 测试注入；默认 rAF
  theme?: ThemeName,
  reducedMotion?: boolean,
  initialCamera?: CameraSnapshot | null,
  initialSection?: Partial<SectionState>,
  shareSceneManager?: boolean,         // 默认 true（单例）
  callbacks?: {
    onHoverFace?(id), onHoverEdge?(id), onToggleFace?(id), onToggleEdge?(id),
    onClearSelection?(), onBoxSelect?(faces, edges), onEdgeSelectionChange?(ids),
    onMeasurement?(m), onSectionChange?(section), onContextMenu?({x,y}),
    onToolChange?(tool), onInteractionChange?(interacting)
  }
})

setMesh({ source: RenderMeshSource|null, growthProgress, showGhost })
setDisplayStyle(style) · setProjection(p) · toggleProjection() · setTheme(theme)
setSection(section) · toggleSection() · flipSection() · getSection()
setSelection(faceIds) · setSelectionFilter(filter) · clearEdgeSelection() · getSelectedEdgeIds()
setAnchorMarkers(markers) · setShowGrid(v)
setTool(tool) · getTool() · cancelTool()
fit() · resetView() · setStandardView(view) · setViewDirection(dir)
serializeCamera() · restoreCamera(snapshot) · getCameraInfo() · getStats()
getContextMenuContext() · addMeasurement(m) · clearMeasurements() · getMeasurements()
dispose()   // 幂等；释放全部几何/材质/监听/单例引用
```

`CameraController` 额外公开纯几何能力：`fit(Box3)`、`setStandardView(view,{animate})`、
`zoomAtNdc(ndc,factor)`（返回被锚定的世界点）、`getViewDirection()/getCameraUp()/getCameraPosition()`、`serialize()/restore()`。

### 3.2 单例与注入缝

- `acquireSharedSceneManager(options)` / `releaseSharedSceneManager(manager)`：引用计数，最后一个消费者释放时 `dispose`；**renderer 只在该处创建一次**。
- `getSharedRendererFactoryCalls()`：验收探针（渲染器创建总次数）。
- `RendererFactory`、`FrameScheduler`：唯一注入点；测试替身 `engine/__tests__/testDoubles.ts`（不改变生产路径）。

### 3.3 命令表（G2 接线）

```ts
viewportCommands: Record<ViewportCommandId, {
  id; title; keywords; keys?; run(): boolean
}>
runViewportCommand(id)             // 无引擎时：store 级命令可独立工作（返回 false 表示未接线）
registerViewportCommandHandlers({…}) // 返回注销函数；Viewport3D 挂载时注册
matchViewportKey(eventLike)        // F/1..7/X/Shift+X/W/V/G/P/Esc；Ctrl/Meta/Alt 一律放行给 G2
contextMenuItems(context)          // 数据描述（含 disabledReason/checked）；G2 可用自己的 Menu 渲染
```

`ViewportHUD` 也使用同一张表（HUD 按钮/右键菜单点击 → `runViewportCommand`），保证"组件内直接用"与"上层接线"行为一致。

---

## 4. 测试清单（15 文件 / 101 条，jsdom）

| 文件 | 条数 | 覆盖 |
|---|---|---|
| `engine/__tests__/SceneManager.test.ts` | 9 | 工厂仅 1 次、canvas 挂载、按需渲染/静止 0 帧、续帧、DPR 上限 2、resize、contextlost 计数、dispose 幂等、重复创建销毁、主题切换、无 WebGL 降级 |
| `engine/__tests__/CameraController.test.ts` | 10 | 6+1 标准视图方向/up 基、fit 八角点在视锥内、**光标锚定缩放 NDC 不变**、投影切换、pan、序列化恢复、非法快照回退、180ms 过渡、reduced-motion 立即、视图标签由朝向推导 |
| `engine/__tests__/Picker.test.ts` | 8 | 面命中 + 面 id 映射、**miss 返回 null（VP-4）**、三角索引越界、边像素容差、选择过滤、框选面心、面心计算、点到线段距离 |
| `engine/__tests__/Materials.test.ts` | 9 | 四档样式映射、Zebra→线框+免责、token 派生色、样式就地切换、主题重着色、dispose×1、面子集几何、边子集几何、EdgesGeometry 兜底 |
| `engine/__tests__/Clipping.test.ts` | 7 | 平面符号（z 未翻转/翻转/x/y）、材质挂接/变更不重编译、轴循环、免责文案 |
| `engine/__tests__/Overlays.test.ts` | 4 | 测量引线/标签、锚点标记、相机后方隐藏、清理 |
| `engine/__tests__/ToolRegistry.test.ts` | 5 | 默认/光标/提示/Esc/订阅/仅三种诚实工具 |
| `engine/__tests__/ViewportEngine.test.ts` | 9 | **单上下文回归**、mesh/边/ghost 构建、更新去重与旧代际释放、选中面几何只含该面三角、测量标注（网格精度）、首次 fit + 标准视图、工具/右键上下文、共享单例复用、dispose 幂等 |
| `__tests__/viewCubeMath.test.ts` | 6 | 6 面/4 角顶点、iso 可见 3 面、画家排序、8 角方向/中文标签、triad 投影 |
| `__tests__/ViewCube.test.tsx` | 5 | **6+8=14 个按钮**、点击切视图、点击角视图、键盘 Enter/Space + aria-label、active 面 |
| `__tests__/ViewportHUD.test.tsx` | 7 | 视图标签/投影/工具提示、四档样式命令、剖切"近似"面板、性能 HUD/步索引、警告+重试、WebGL 降级文案、triad/选择计数 |
| `__tests__/Viewport3D.test.tsx` | 6 | **jsdom 无 WebGL 优雅降级**、工厂仅 1 次 + 卸载 dispose、键盘 F/V/Esc（Ctrl 不拦截）、右键菜单真实工作、加载态、mesh 失败重试 |
| `__tests__/viewportCommands.test.ts` | 5 | 键盘映射/OS 组合键放行、无引擎 store 命令、引擎命令委托、右键菜单 disabled 原因/勾选、元数据完整 |
| `__tests__/viewportStore.test.ts` | 8 | 默认值、W 循环、剖切动作/轴序、stats 合并去重、warnings 去重、选择镜像、测量上限、reset |
| `__tests__/hostAdapter.test.ts` | 3 | 风格词表双向映射、真实 engine/store 驱动、标准视图/重置 |

**关键回归断言（硬验收）**：
`ViewportEngine.test.ts` 第一例在 hover（真实 pointermove 事件）→ `setSelection` → `setDisplayStyle` → `setSection` → `toggleProjection` → `handleResize` → 再回退全部状态之后，断言 `factory` 调用次数 `=== 1`、`renderer.disposeCalls === 0`；卸载后 `disposeCalls === 1` 且 canvas 移除。

---

## 5. 状态契约

### 5.1 `src/store/viewportStore.ts`（新增，zustand）

```ts
useViewportStore: {
  // 显示
  displayStyle: "shaded" | "shaded-edges" | "wireframe" | "transparent"
  projection: "perspective" | "orthographic"
  viewLabel: StandardView | "custom"
  showViewCube: boolean;  showGrid: boolean
  // 交互
  tool: "select" | "measure" | "section"
  selectionFilter: "all" | "face" | "edge"
  section: { enabled; axis: "x"|"y"|"z"; value; flipped }
  hoveredFace: number | null;  hoveredEdge: number | null
  selectedFaceIds: number[];   selectedEdgeIds: number[]
  selectionStats: { faces; edges }
  // 健康/统计（rAF 产出 + 250ms 采样写入）
  stats: { triangles; frameMs; calls; frames; rendered }
  meshWarnings: string[]
  webglAvailable: boolean
  cameraSnapshot: CameraSnapshot | null   // 可序列化相机（恢复用）
  measurements: ViewportMeasurement[]     // 会话内测量记录
  // actions: setDisplayStyle/cycleDisplayStyle/setProjection/toggleProjection/setViewLabel/
  //   toggleViewCube/toggleGrid/setTool/setSelectionFilter/setSection/toggleSection/
  //   flipSection/cycleSectionAxis/setHoveredFace/setSelectedFaceIds/setStats/
  //   setMeshWarnings/addMeshWarning/setWebglAvailable/setCameraSnapshot/…/reset
}
```

### 5.2 与 `cadStore` 的边界（**未修改 cadStore 一个字节**）

| cadStore 字段 | 用法 | 说明 |
|---|---|---|
| `steps` / `activeStepIndex` | 只读（selector + subscribe） | 解析 `resolveMeshSource` |
| `activeDecodedMesh` / `activeDecodedMeshStepIndex` / `growthProgress` / `showGhostVolumes` | 只读 | 进入 `engine.setMesh` |
| `meshLoading` / `meshLoadError` | 只读 | HUD 三态 + 重试（调用既有 `loadBinaryMeshForStep`） |
| `hoveredFaceId` / `selectedFaceIds` | 读写（**仅调用既有 action** `setHoveredFaceId` / `toggleSelectedFaceId`） | 检查器（G5）仍以此为唯一选择真源；viewport 只是另一个消费者 |
| `sectionCutZ` | 只读（一次性初始化 + 变更镜像） | 旧 App 滑杆仍是只读源；新滑杆写 `viewportStore.section`（Lead 集成后旧滑杆删除即可） |
| `showZebraStripes` | 只读 | 映射为 wireframe + H2 警告 |
| `sketchMode` | 只读 | 切顶视 + H3 警告（不宣称草图模式） |
| `spatialAnchors` | 只读 | 只读锚点标记 + H17 提示 |
| `mockMode` | 只读 | 区分"Mock 无二进制端点"与"live 二进制失败"两种提示 |

`viewportStore` 不反向写入 cadStore 的 mesh/进度/选择状态以外的任何字段；机械可验证：`grep "set({" features/viewport store` 无 cadStore 写操作，`setHoveredFaceId/toggleSelectedFaceId` 两处为动作调用（与旧视口一致）。
**`git status --short` 中 `apps/workbench-ui/src/store/cadStore.ts` 无任何改动**（未修改、未删除、未新增字段）。

---

## 6. 性能措施

| 措施 | 实现 | 证据 |
|---|---|---|
| 单 rAF、按需渲染 | `invalidate()` 合并调度；`executeFrame` 仅在调度帧渲染；帧监听返回 `true` 才续帧 | `SceneManager.test.ts`（静止 3 次 flush = 0 render） |
| 单 WebGL 上下文 | `acquireSharedSceneManager` 引用计数；`RendererFactory` 包裹计数 | `ViewportEngine.test.ts` 单上下文回归 |
| DPR 上限 | `setPixelRatio(min(devicePixelRatio, 2))`，resize 时重设 | `SceneManager.test.ts > applies min(devicePixelRatio,2)` |
| 避免整对象订阅 | React 侧全部 `useStore(s => s.field)` 细粒度 selector；HUD 数据 250ms 采样 | `Viewport3D.tsx` |
| hover 零重建 | hover 仅重建"单面三角子集"几何（`createFaceSubsetGeometry`），mesh/材质复用 | 单上下文回归 + `highlights only the triangles of the selected face` |
| 渲染循环不 setState | rAF 只更新 three 对象 + overlay DOM；store 由 interval 采样 | `Viewport3D.tsx`（`STATS_SAMPLE_INTERVAL_MS`） |
| 不重算法向 | 仅法向缺失时 `computeVertexNormals` | `buildSolidGeometry` |
| dispose 全释放 | 当前 mesh 代际用 `createDisposalRegistry`（复用既有 `lib/meshSource`）跟踪；高亮 overlay 几何单独释放；材质一次性释放；`SceneManager` 释放 renderer/observer/rAF/scene 残留 | `SceneManager.test.ts`、`ViewportEngine.test.ts` |
| 交互期关模糊（D-050） | 拖拽/滚轮/调深度时 `document.documentElement.dataset.interacting = "true"`，180ms 空闲后移除；`dispose` 兜底清理 | `ViewportEngine.beginInteraction/finishInteraction` |

单帧预算：HUD 真实显示最近一帧的 `frameMs`（不伪造 FPS）；预算红线（≤16ms）由外壳/G7 在真实 GPU 上抽测，WP-G3 提供数字但不虚构。

---

## 7. 诚实性处置（05 报告 §6.2）

| ID | 本项目里的处置 | 位置 |
|---|---|---|
| **H2** Class-A Zebra | 改名「线框」；`legacyZebraMapping()` 返回 wireframe + 固定免责文案"旧 Class-A Zebra 已更名线框；不提供曲率/斑马渲染"；显示样式 tooltip 同样声明 | `Materials.ts`、`types.ts`、HUD 警告 chip、测试 |
| **H3** 2D Sketch | 不提供"草图模式"；旧 `sketchMode` 只执行"顶视"并输出「顶视（实验性：仅相机对齐，非草图模式）(H3)」 | `Viewport3D` 警告、`VIEWPORT_COPY` |
| **H4** Cut Z | 全程命名「可视裁剪（近似）」；`SECTION_DISCLAIMER`/`DETAIL` 说明"客户端裁剪平面，非精确剖面几何；精确剖面需内核 MCP 通道"；HUD 剖切面板常显 StatusPill(degraded) | `Clipping.ts`、HUD、测试 |
| **H9** 时间线播放 | 不在 WP-G3 范围（G4 负责）；视口只显示步索引，不宣称 4D 播放 | HUD `viewport-step` |
| **H13** 自愈徽标 | 视口警告区显示 `healing_warning` 的 requested→fallback + reason（不隐藏降级事实） | `Viewport3D.tsx` warnings |
| **H14** 网格降级 | 三态显式：加载（Skeleton/Spinner）、二进制失败（degraded pill + JSON 兜底说明 + 真实重试按钮）、内核未含网格（`mesh_included=false` 说明，`data-testid="viewport-no-mesh"`）、无 steps（空态） | `Viewport3D.tsx` |
| **H17** 锚点 | 锚点标记只读；有锚点时显示"锚点标记仅表示已记录的语义选区" | `VIEWPORT_COPY.anchorsReadOnly` |
| 测量精度 | 所有测量标签带 `≈ … · 网格精度`（拾取点来自三角化网格，不是 B-rep） | `formatGridLength/formatGridAngle`、测试 |
| 性能 HUD | WebGL 不可用时显示"WebGL 不可用（降级）"，不显示 0 帧假数据 | HUD 测试 |

---

## 8. 已知限制（如实记录，不做假承诺）

1. **jsdom 不覆盖真实 WebGL**：单上下文/DPR/ResizeObserver 的真实 GPU 行为只由注入替身验证；真实浏览器复测（`webglcontextlost` 计数、≥30fps 拖拽）留待 G7 验收（`--app` Edge/Chrome 窗口）。
2. **ViewCube 拖动轨道未实现**：6 面 + 8 角点击/键盘对齐已实现；"拖动立方体连续轨道"（Fusion 行为）未做，属可选 P1。
3. **框选精度**：按"面中心落入矩形 / 边中点落入矩形"判定（任务书口径），不是多边形-矩形裁剪；结果会略偏保守。
4. **角度测量交互**：交互流程为"2 点=距离，第 3 点=角度（第 2 点为顶点）"；`engine.addMeasurement()` 也支持程序化角度记录。未有独立的"角度模式"胶囊。
5. **剖切为客户端近似**：无剖面封盖/真几何（需内核 `aether_render_section_cut` HTTP 面，本轮零 Rust 改动）。
6. **高亮子集几何每次 hover 重建**（O(面三角数)）：对当前零件规模（万级三角以内）可忽略；若未来大装配需改为 attribute 派生/实例化。
7. **主题切换重建网格/轴 helper**（`GridHelper` 颜色不可变），但**不重建 renderer/material**；材质仅改色。
8. **`sectionCutZ` 单向镜像**：旧 App 滑杆仍是只读源；新 HUD 深度写 `viewportStore`。G1 删除旧滑杆后此镜像自动失效（代码保留无副作用）。
9. **测量记录会话内全局（单视口）**：不持久化、不进 `history`（G2/G5 可接管）。
10. **全仓门禁并非全绿（非 WP-G3 原因）**：见 §9。

---

## 9. 门禁现状（2026-12-08 23:43 最终复跑）

```bash
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"
cd /g/newcad

# WP-G3 类型（全仓输出经 grep 过滤，WP-G3 路径 0 条）
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
# → 全仓 4 条错误，全部在并发中的 WP-G4 测试文件：
#   src/features/timeline/TimelineDrawer.test.tsx(14,108,131,156) — setState 参数类型
#   日志末尾 "# WP-G3 paths only (expect none): (none)" 见 logs/tsc.log

# WP-G3 单测（最终）
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/viewport
# → Test Files 15 passed (15) · Tests 101 passed (101) · exit 0

# 全仓单测（记录于 logs/vitest-full.log）
node "$PNPM" --dir apps/workbench-ui exec vitest run
# → 51 passed / 2 failed files · 421 passed / 428 tests
#   失败均非 WP-G3 写域，属并行中的 WP-G0 / WP-G2：
#   - src/styles/token-contract.test.ts（7 条，G0 token 契约仍在收敛）
#   - src/commands/registry.test.ts（1 文件加载失败，G2 在飞）
```

**结论**：WP-G3 写域内 `tsc` 0 错、`vitest` 101/101 绿（且既有 58 条 + 其它 WP 用例不受影响：全仓 421/428 通过，7 条红项均在 G0/G2 写域）。并行 WP 的最终合并/复跑由 Lead 在 W4 完成；本 WP 未越域修改任何文件。

---

## 10. 后续 WP 集成点（Lead / G1 / G2）

1. **挂载**（G1 中央面板）：
   ```tsx
   import { Viewport3D } from "../features/viewport";
   <div className="relative h-full min-h-[320px] min-w-[480px]">
     <Viewport3D onReady={(engine) => setCommandHost({
       viewport: engine ? createViewportHostApi(engine) : undefined,
       filter: engine ? createViewportHostFilterApi(engine) : undefined,
     })} />
   </div>
   ```
   - 容器必须有确定高度（组件填 `h-full w-full`）；卸载时自动 `dispose`（canvas/HUD/overlay 全部清除）。
   - 不传 `theme`：自动跟随 `<html data-theme>`（`MutationObserver`）。
   - 测试注入：`rendererFactory` / `scheduler` props（生产不传）。

2. **命令层接线**（G2）：
   - `import { viewportCommands, runViewportCommand, contextMenuItems } from "../features/viewport"`；`viewportCommands[id].run()` 可直接作为命令 `execute`。
   - 引擎级命令在视口挂载前返回 `false`（诚实 pending），挂载后自动可用；`registerViewportCommandHandlers` 由 `Viewport3D` 内部完成。
   - 快捷键：`F / 1..7 / X / Shift+X / W / V / G / P / Esc` 只在视口聚焦时生效；任何 Ctrl/Meta/Alt 组合由 G2 全局层接管（`matchViewportKey` 直接返回 null）。
   - 右键菜单：`contextMenuItems(context)` 返回 `{id,label,shortcut,disabled,disabledReason,checked,kind,action}`；G2 可用自己的 Menu 组件渲染，`action` 已封装真实行为。

3. **旧视口删除**：确认新外壳使用 `features/viewport/Viewport3D` 后，可删除 `src/components/Viewport3D.tsx` 与 `App.test.tsx` 中的旧 mock（Lead/W4 范围内操作）。

4. **G5 检查器**：选择真源仍是 `cadStore.selectedFaceIds/hoveredFaceId`；面 hover 读数可用 `viewportStore.hoveredFace` + `activeStep.faces` 对齐；边选择计数在 `viewportStore.selectedEdgeIds`（cadStore 暂无边选择字段，G5 需扩契约时由 Lead 决策）。

5. **G4 时间线**：拖 `growthProgress` 时视口会重建当前代际网格（这是几何变化，必须重建）；播放时建议保持 `activeStepIndex` 不变以复用解码网格。

6. **G6 交付/诊断**：`viewportStore.stats`（triangles/calls/frameMs/frames/rendered）与 `webglAvailable` 可直接用于状态栏/诊断中心；`viewportStore.meshWarnings` 是视口侧的诚实警告汇总。

7. **已知 G2 类型冲突**：`src/commands/host.ts` 的 `ViewportCommandApi.setSection?/startMeasure?` 目前触发 G2 自身 mapped-type 报错（`InvokeViewport` 参数不接受 "setSection"/"startMeasure"），与本 WP 无关；`hostAdapter.ts` 已按该接口形状实现，待 G2 修复其类型后即可注册。
