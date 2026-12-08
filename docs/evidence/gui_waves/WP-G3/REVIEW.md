# WP-G3 · 3D 视口引擎重写 — 独立审查

- 审查者：`rev-g3`（独立复核，只读；未改代码、未 commit）
- 审查时间：2026-12-09 00:00 – 00:12（Asia/Shanghai）
- 被审对象：`apps/workbench-ui/src/features/viewport/**`（engine 9 + 组件 3 + 命令/适配/数学）、`src/store/viewportStore.ts`、`src/lib/viewportMath.ts`、`docs/evidence/gui_waves/WP-G3/REPORT.md`（线索，非证据）
- 基线：worktree `HEAD=cb37530`（G0 已提交）+ 未提交的 G1–G7 并行产物
- 方法：完整自跑 tsc / 两轮 vitest + 逐行源码审阅 + **2 组临时运行时探针**（跑完即删，工作树无残留：`git status` 已验证）+ 对照 three r170 源码核对裁剪符号约定
- 说明：**审查期间 W4 集成正在落地**（`src/integration/` 于 00:02–00:03 出现、`main.tsx` 00:0x 改为挂载新视口、`dist/` 于 00:04 被集成波次重建）。本文所有结论区分「WP-G3 交付物」与「审查期并行变化」。

---

## ① 判定

**> 有条件通过（Conditional Pass）**

- **P0 = 0**：未发现单 WebGL 上下文被破坏、渲染器/hover 路径重建、静止帧泄漏、几何/材质泄漏、相机数学错误或 cadStore 污染。
- **P1 = 3**：1 条诚实性错误陈述（live 模式恒报"JSON 兜底"）、1 条测量交互/清理死路（Esc 提交草稿 + 无清除入口）、1 条 G2 命令接线缺口（`zoomIn/zoomOut` 将永久 pending）。
- **P2 = 11**：多为报告口径/边缘路径/可选交互（见 ④）。
- 放行 W4 集成；**P1-1、P1-2 必须在 G7 验收前修复**（涉及诚实性与用户可见功能），P1-3 建议 W4 顺手补齐（约 10 行）。

八维度：**6 通过 / 2 有条件通过（诚实命名、报告准确性）**；逐条见 ③。

---

## ② 实测摘要（自己跑，非引用 REPORT）

| 检查 | 命令 | 结果 |
|---|---|---|
| 类型 | `pnpm --dir apps/workbench-ui exec tsc --noEmit` | **exit 0，全仓 0 条错误**（00:09 复跑；审查开始时 23:50 亦为 0，REPORT §9 的"4 条 G4 错误"已被并行修复） |
| WP-G3 单测 | `vitest run src/features/viewport src/lib` | **15 files / 101 tests passed，exit 0**（23:50、00:09 两次一致，3.2–3.3s） |
| 全仓单测（第一次快照 23:51） | `vitest run` | 61 files：57 通过 / 4 失败；510 tests：503 通过 / 7 失败。红项：`NumberInput.test.tsx`×3、`TableDialog.test.tsx`×1、`Popover.test.tsx`×1（G0 primitives）+ `commands/catalog.test.ts`×2（G2）——**均不在 WP-G3 写域** |
| 全仓单测（第二次快照 00:09） | `vitest run` | **63 files / 518 tests 全绿，exit 0**（并行 WP 已修完上述红项并新增测试） |
| 渲染器创建点 | `grep -rn "new THREE.WebGLRenderer" src` | 新代码仅 **`engine/types.ts:94`**（`createDefaultRendererFactory`，唯一调用方 `SceneManager.ts:99/318`、`sharedSceneManager.ts:47/52`）；旧 `components/Viewport3D.tsx:159` 仍在文件中但**已无任何 import**（见 ⑤） |
| 定时器 | `grep -rn setInterval src/features/viewport` | 仅 `Viewport3D.tsx:340`（250ms HUD 采样）；rAF 仅 `engine/types.ts:66-67`（可注入 scheduler） |
| ResizeObserver | `grep -rn ResizeObserver` | 仅 `SceneManager.ts:360-362`（无则回退 window resize，`:367-370`） |
| DPR | `grep -n setPixelRatio` | `SceneManager.ts:220/320`；`pixelRatio()` = `clampNumber(dpr,1,2)`（`:200-206`） |
| 硬编码/外链/新依赖 | grep `#hex`、`https?://`、`git diff package.json/lock` | 0 条 hex 颜色、0 条外链（仅 SVG 命名空间 `www.w3.org`）、package.json 与 lockfile **零改动** |
| 写域/纪律 | `git status`、`git diff --name-only` | cadStore.ts、旧 `components/Viewport3D.tsx`、`dist/`、`prebuilt.integrity.sha256` 在 **WP-G3 交付时刻均零改动**；G3 只新增白名单内 37 个文件（`docs/evidence/gui_waves/WP-G3/logs/inventory.txt`，实测总计 9,054 行） |
| 运行时探针 A（StrictMode） | 临时 tsx 测试，跑完删除 | factory 调用 = **2**、共享计数器 = **2**、首实例 dispose = 1（无泄漏，但 dev 下"每挂载 1 次"不成立） |
| 运行时探针 B（静止帧） | 同上 | 首网格 fit 后：`renderCalls=1`，再 flush 300 帧后仍 `renderCalls=1`、`pending=0` ⇒ **引擎级静止 0 帧成立** |
| 运行时探针 C（legacy zebra） | 同上 | store `displayStyle="shaded"`，引擎实际 `"wireframe"`（UI 与渲染不一致，潜伏） |
| 运行时探针 D（兜底警告） | 同上 | 已持有 **binary decoded mesh** 时仍渲染警告 "网格走二进制端点；当前为 JSON 兜底。"（假降级，见 P1-1） |
| 运行时探针 E（Esc 语义） | 同上 | 2 点草稿按 Esc：measurements **0 → 1**（记录 18.18mm，工具退回 select）⇒ Esc 是"提交"不是"取消" |
| 运行时探针 F（角度） | 同上 | 3 次点击 ⇒ `kind="angle"`、`≈117.2° · 网格精度`（角度流程可用） |
| 裁剪符号（对照 three r170） | 读 `node_modules/three` | `clipping_planes_vertex.glsl.js`: `vClipPosition = -mvPosition.xyz`；片元 `dot(vClipPosition,n) > w` ⇒ 丢弃 `n·p + c < 0`。`Clipping.ts:58-71` 的 `(0,0,-1, c=value)` 约定与 r170 一致，未翻转 |

> 8 条 grep/探针结论均可复现；探针文件为临时文件（`src/__rev_probe*.test.tsx`），已在同一命令内删除，`git status` 无残留。

---

## ③ 八维度结论 + 证据

### 1. 单一 WebGL 上下文 — **通过**
- 创建路径唯一：`engine/types.ts:88-98` → `SceneManager.ts:315-329`（`rendererAttempted` 保证每 manager 至多一次）→ 引用计数单例 `sharedSceneManager.ts:41-68`（最后一个消费者释放时才 dispose）。
- hover / 选择 / 显示样式 / 剖切 / 投影 / resize 全路径不重建：`ViewportEngine.test.ts:44-84` 在真实 pointermove + 6 种状态变更后断言 `factory === 1`、`renderer.disposeCalls === 0`；共享单例复用/重建见 `:188-208`。
- 引用计数正确：`acquire` 先 +1 再判活（`sharedSceneManager.ts:42-46`），`release` 仅在 `sharedManager === manager` 时递减、归零才 dispose（`:62-68`）；`ViewportEngine.dispose()` 有 `disposed` 幂等门（`:577-580`）。
- StrictMode：**无泄漏、无提前 dispose**（React 先 setup 再 cleanup：实例 1 完全 dispose 后才创建实例 2，任意时刻 ≤1 个存活上下文）；但 dev 下创建次数为 2（P2-1，报告"恒为 1 次"需限定）。生产构建的 StrictMode 不重复调用 effect，dist 不受影响。
- `RendererFactory` 注入仅用于测试/未来 WebGPU：生产默认 `createDefaultRendererFactory`，`Viewport3D` 仅透传 props（`Viewport3D.tsx:65-67`）。

### 2. 生命周期与性能 — **通过**
- 单 rAF + 按需渲染：`SceneManager.ts:247-259/391-418`；`invalidate()` 合并、帧监听返回 `true` 才续帧。实测：manager 级 `SceneManager.test.ts:45-77`，引擎级探针 B（300 帧 flush 后 0 增量、pending 0）。
- `ResizeObserver` + `setPixelRatio(min(dpr,2))`：`SceneManager.ts:200-233/358-389`；测试 `SceneManager.test.ts:79-92` 用 `devicePixelRatio=3` 断言 `pixelRatio()===2`、`renderer.pixelRatios[0]===2`，尺寸与 aspect 同步断言。
- dispose 幂等且全释放：rAF cancel、observer disconnect、监听移除、geometry（按代际 `createDisposalRegistry`）/材质/renderer 释放（`SceneManager.ts:156-185/500-512`；`ViewportEngine.ts:577-623`）；测试 `SceneManager.test.ts:102-126`、`ViewportEngine.test.ts:210-216`。
- HUD 不每帧 setState：渲染循环仅更新 three 对象 + overlay DOM（`ViewportEngine.handleFrame:927-933`），数据由 `Viewport3D.tsx:338-350` 的 250ms 采样写入 store；`ViewportHUD` 只读 store。
- 交付报告声明的 dispose 计数（`disposedResources`）与 `STATS_SAMPLE_INTERVAL_MS=250` 均与代码一致。
- 遗留 P2：采样无条件 `setCameraSnapshot(新对象)`（4Hz store 通知）、DPR 变化但尺寸不变时不刷新、共享单例多消费者路径未测（见 ④）。

### 3. 相机与拾取正确性 — **通过**
- 数学断言是**数值型**而非"不抛错"：
  - 标准视图基/up：`CameraController.test.ts:25-40`（对每个视图断言方向点积 >1−1e-6；front up=+Z、top up=+Y、bottom up=−Y）；
  - fit：`:42-64` 把 8 个包围盒角点投影后断言 `|ndc| ≤ 1`；`viewportMath.ts:200-213` 取 min(垂直,水平) FOV + 1.2 padding；
  - 光标锚定缩放：`:66-83` 断言缩放前后锚点屏幕坐标误差 <1e-4、半径恰好 ×0.5；推导见 `viewportMath.ts:222-252`（本人复核：`target' + f·r·dir = f·camera + (1−f)·anchor`，锚点不动成立）；
  - 正交/透视共用球坐标、正交半高 = `radius·tan(fov/2)`：`CameraController.ts:446-459`，切换保视感；
  - pan：`CameraController.test.ts:97-108` 断言半径不变、target 在屏幕平面内移动。
- 拾取：miss 返回 `null`（`Picker.ts:129-144`，VP-4 已真修）；边容差 6px（`:147-187`，pointer 传参 `ViewportEngine.ts:942-947`）；框选按 faceId 面心（`Picker.ts:232-274`，`buildFaceCentroids` 以 `triangleFaceIds` 为键）；面/边过滤（`:195-207`）。测试 `Picker.test.ts:50-65/81-96/106-125`（含 `distance≈200`、面心 16.67、容差内命中）。
- 剖切几何符号与 three r170 一致（见 ② 对照），轴/翻转/材质挂接均有数值断言（`Clipping.test.ts:26-53`）。
- 已知近似（报告 §8 已披露）：框选是面心落入矩形而非多边形裁剪；边拾取无遮挡判断且 `filter=all` 时面优先。

### 4. 诚实命名（05 §6.2） — **有条件通过**
| 项 | 核查结果 | 证据 |
|---|---|---|
| H2 Zebra→线框 | ✅ 四档样式命名"线框/着色/着色+边线/半透明"；旧 `showZebraStripes` 映射 wireframe 且带免责文案 | `types.ts:70-84`、`Materials.ts:240-250`、`Viewport3D.tsx:118-125/640-645` |
| H3 2D Sketch | ✅ 不提供草图模式；旧 `sketchMode` 仅切顶视并输出"实验性：仅相机对齐，非草图模式 (H3)" | `Viewport3D.tsx:127/313-317`、`types.ts:330` |
| H4 Cut | ✅ 全程"可视裁剪（近似）" + degraded StatusPill + 详情"客户端裁剪平面，非精确剖面几何" | `Clipping.ts:24-29`、`ViewportHUD.tsx:228-273`、`Viewport3D.test.tsx:131` |
| 测量→网格精度 | ✅ 长度/角度标签均带「≈ … · 网格精度」（引擎实测 18.18mm/117.2° 均带该后缀） | `viewportMath.ts:351-358`、`ViewportEngine.ts:1231/1246/1258` |
| H13 自愈 / H14 网格降级 / H17 锚点 | ✅ requested→fallback+reason；加载/二进制失败/`mesh_included=false`/无 steps 四态；锚点只读文案 | `Viewport3D.tsx:128-135/460-513`、`types.ts:318-331` |
| H9 播放 | ✅ 视口不宣称 4D 播放，只显示"步 n/m" | `ViewportHUD.tsx:417-424` |
| **扣分项** | ❌ live 模式**恒报**"网格走二进制端点；当前为 JSON 兜底。"（探针 D：已持 binary decoded mesh 仍显示；错误的数据源陈述 + 假降级） | `Viewport3D.tsx:125`、`types.ts:321` |
| 次级扣分 | 用户可见文案夹带内部审计编号（H2/H3/H4/H14/H17，共 5 处）；VP-3 hover 读数未落在视口 chrome（仅回调给 cadStore/G5）；触屏双指 pinch 未实现（触控板 pinch→wheel 可用） | `types.ts:76/318/330-331`、`Viewport3D.tsx:177-181`、`ViewportEngine.ts:1080-1096` |

### 5. 与 store 的耦合 — **通过**
- `cadStore.ts` **零改动**（`git diff` 空）；`viewportStore` 不 import cadStore，依赖方向单向。
- React 侧细粒度订阅：`Viewport3D.tsx:99-114` 逐字段 selector + `:291-336` 命令式 subscribe，只对 geometry 相关字段调用 `setMesh`（hover 改 `hoveredFaceId` 不触发重建）；HUD 同样逐字段（`ViewportHUD.tsx:96-109`）。
- 只经既有 action 写 cadStore：`setHoveredFaceId` / `toggleSelectedFaceId`（`Viewport3D.tsx:177-201`），无越权写。
- 旧字段处置：`sectionCutZ` 单向只读镜像（`:308-312` + 挂载初值 `:236-243`）并注明 G1 删旧滑杆后失效；`showZebraStripes`→wireframe+警告；`sketchMode`→顶视+警告；`showGhostVolumes`/`spatialAnchors` 只读。
- 遗留 P2：legacy zebra 打开时用户改显示样式只改 store、引擎被强制 wireframe（探针 C）；新外壳已无该开关 writer，故为潜伏问题；采样 4Hz 的无条件 `setCameraSnapshot` 造成持续 store 通知。

### 6. jsdom 降级 — **通过**
- 无 WebGL 优雅降级：`createDefaultRendererFactory` 预检抛错 → `SceneManager.tryCreateRenderer` 捕获 → `webglAvailable=false`，场景图/相机/HUD 仍工作、不抛错（`types.ts:88-93`、`SceneManager.ts:315-328`、测试 `SceneManager.test.ts:146-161`）。
- 组件级：`Viewport3D.test.tsx:39-46` 断言 `data-webgl="false"` + `viewport-fallback` + HUD + 空态；另有加载态/失败重试/键盘/右键真实行为（`:48-152`）。
- 新测试确实覆盖引擎逻辑而非只 render：SceneManager 9 条、Camera 10、Picker 8、Materials 9、Clipping 7、Overlays 4、ToolRegistry 5、ViewportEngine 9 均为引擎/纯函数断言（单上下文、0 帧、DPR、dispose、命中映射、符号、数值）。
- 已披露限制：真实 GPU 上下文/RO/DPR 行为仅由替身验证，留 G7 真机复测（报告 §8.1）。

### 7. 纪律 — **通过**
- 零新依赖（package.json/lockfile 未动）；零外链（仅 SVG `www.w3.org` 命名空间）；无硬编码色（材质色全部由 `design/tokens.ts` 派生，`Materials.ts:75-98`）；`#hex` 0 条。
- 旧组件未删除、未修改、未被 import（`components/Viewport3D.tsx` 保持原样），既有 63 文件/518 测试全绿（00:09）。
- dist/清单：**WP-G3 交付时刻（23:43）零改动**；审查期间 00:04 集成波次重建了 `dist/` 与 `prebuilt.integrity.sha256`（G7/W4 行为，不归 G3；新视口尚未进该构建产物）。
- 白名单：G3 只新增 `features/viewport/**`、`store/viewportStore.ts`、`lib/viewportMath.ts`、`docs/evidence/gui_waves/WP-G3/**`；`design/tokens.ts` 的 `viewportColors` 属 G0 已提交内容（`git show HEAD` 可证），非 G3 越域。
- P2：公共 barrel 导出测试专用 API（`engine/index.ts:15-16/77`）。

### 8. 报告准确性 — **有条件通过**
| 报告声明 | 实测 | 结论 |
|---|---|---|
| 15 文件 / 101 条 | 15 / 101（两次复跑一致） | ✅ |
| §4 各文件条数（9/10/8/9/7/4/5/9/6/5/7/6/5/8/3） | 与 vitest 输出逐文件一致 | ✅ |
| 文件清单与行数（ViewportEngine 1365 等） | `wc -l` 全部一致；总行数报告写 9,006，实测 9,054 | ⚠️ 轻微 |
| tsc "全仓仅 4 条 G4 错误、G3 路径 0" | 报告时点属实（其日志可查）；审查时已全仓 0 | ✅/快照 |
| §9 全仓 421/428、2 红（G0/G2） | 报告时点快照；审查时已 518/518 全绿 | ⚠️ 快照过期，非虚假 |
| "RendererFactory 全路径恒为 1 次" | 无 StrictMode 成立；`main.tsx:17` 是 StrictMode，dev 下为 2（探针 A） | ⚠️ 需限定为"每挂载 1 次/生产构建" |
| §6 "rAF 只更新 three 对象 + overlay DOM，store 由 interval 采样" | stats 确实只在采样写；但 hover 回调和 tool 回调由 `handleFrame → processPendingHover` 触发写 store（变更驱动，非每帧） | ⚠️ 措辞需精确 |
| §8 未覆盖项（ViewCube 拖动/剖切封盖/角度交互/GPU 复测） | 属实且与代码一致（角度"交互模式"确实只有 2 点/3 点流程） | ✅，但未列：正交 fit/锚定数值、主题切换引擎级、StrictMode、共享多消费者、DPR 无 resize 变更、触屏 pinch |
| §10.7 "G2 `ViewportCommandApi` 的 `InvokeViewport` 类型冲突未修" | 当前 `commands/host.ts:44-68` 已改为直接 interface，G3 `hostAdapter` 结构兼容；但缺 `zoomIn/zoomOut` | ⚠️ 陈述过时（见 P1-3） |
| §2 VP-3"hover 无读数"已修 / VP-14"无触摸"已修 | 视口只把 hover id 交给 cadStore/G5，自身无读数；触屏 pinch 未实现（仅 touch-action+wheel） | ⚠️ 口径过宽 |

---

## ④ P0 / P1 / P2

### P0（阻塞）— 无
未发现：单上下文破坏、hover 重建渲染器、渲染循环 setState 泄漏、dispose 泄漏/双释放、相机/拾取数学错误、cadStore 污染、既有测试被破坏。

### P1（G7 验收前必须修）

| # | 位置 | 影响 | 修法 |
|---|---|---|---|
| **P1-1** | `Viewport3D.tsx:125`（文案 `types.ts:321`） | live 模式下只要有 active step 就推 "网格走二进制端点；当前为 JSON 兜底。"，并以 degraded StatusPill 常显。已持 binary decoded mesh 时（探针 D）该陈述为假：**把正常会话标成降级，并错误陈述当前数据源**，直接违反项目诚实性硬要求 | 复用 `:157-158` 已算出的 `decoded`：仅当 `!decoded` 且 step 有 JSON 网格时才提示 JSON 兜底；或把该文案改为中性说明"网格优先走二进制端点"（不带"当前"断言） |
| **P1-2** | `ViewportEngine.ts:1269-1279`（`cancelMeasurementDraft` 在 2 点时调 `finishMeasurement()`）、`:456-465`、`clearMeasurements` `:474-481` | Esc 在 2 点草稿上**记录测量**而非取消（探针 E：0→1 条 18.18mm）；且 `clearMeasurements` / `viewportStore.clearMeasurements` 无任何 UI/命令/右键菜单入口，标注只能越积越多（≤50），`viewportStore.measurements` 成为只写死状态 | Esc 只丢弃草稿（明确"提交"用 Enter/双击/按钮）；新增 `measurement.clear` 命令并接入 HUD 工具栏或右键菜单，同时清 engine + store |
| **P1-3** | `hostAdapter.ts:60-75/88-127` 对照 `commands/catalog.ts:193-209` | G2 palette 有 `view.zoomIn`/`view.zoomOut`，availability 依赖 `viewport.zoomIn/zoomOut`；G3 host API 未实现 ⇒ 集成后这两条命令**永久 pending**（诚实但永远不可用） | 在 `createViewportHostApi` 增加 `zoomIn: () => engine.cameraController.zoomBy(0.8)`、`zoomOut: () => engine.cameraController.zoomBy(1.25)`，并补进 `ViewportHostApi` 类型（G2 契约为 optional，零冲突） |

### P2（不阻塞，建议修/记录）

| # | 位置 | 影响 | 修法 |
|---|---|---|---|
| P2-1 | `main.tsx:17` + `sharedSceneManager.ts:62-68`；报告 §0/§4 | dev StrictMode 双挂载 ⇒ factory 调用 2 次（探针 A），与"恒为 1 次"的验收表述冲突；无泄漏/无并发双上下文（生产构建不受影响） | 报告限定"每挂载 1 次 / 生产构建 1 次"；或在 `release` 时把 dispose 推迟一个微任务以跨 StrictMode 复用 |
| P2-2 | `Viewport3D.tsx:340-350`（`:348`）+ `viewportStore.ts:278` | 每 250ms 无条件 `setCameraSnapshot(新对象)`（无相等判断）⇒ 静止时仍 4Hz store 通知 + HUD 重渲染；`setStats` 有相等判断但 snapshot 没有 | snapshot 做浅比较（projection/view/theta/phi/radius/target）后再 set；或仅在变化时写 |
| P2-3 | `SceneManager.ts:212-233`（`:216` 提前返回） | DPR 变化但容器尺寸不变（跨屏拖动/系统缩放）时不会重设 `setPixelRatio`，画面会糊/超采样 | 在 syncSize 里同时比较 `pixelRatio()`，变化也走 handleResize 逻辑 |
| P2-4 | `Viewport3D.tsx:640-645` | `showZebraStripes` 打开时 `applyEffectiveDisplayStyle` 强制 wireframe：store/HUD 显示用户选的 "着色"，引擎却是 wireframe（探针 C）。新外壳已无该 flag writer，属潜伏矛盾 | 由 HUD 显示"有效样式"或在 legacy 覆盖时禁用样式控件并给 disabledReason |
| P2-5 | `ViewportEngine.ts:996/1042/1122`、`ViewportHUD.tsx:301-309`、`ToolRegistry.ts:44-50` | "剖切工具"按钮激活不等于打开剖切：此时拖动只改隐藏的 section.value，无任何可见反馈（需 X/右键开） | 激活 section 工具时自动 `toggleSection(on)`，或按钮旁给"X 开关"提示并让 Slider 一直可见 |
| P2-6 | `types.ts:76/318/329-331` | 用户可见文案带内部审计编号 "(H2)/(H3)/(H4)/(H14)/(H17)"，属内部追踪信息泄漏到产品 UI | 审计编号移入代码注释/测试断言，UI 只保留人话免责声明 |
| P2-7 | `Viewport3D.tsx:177-181`；`ViewportEngine.ts:1080-1096`；报告 §2 | VP-3"hover 读数"未进视口 chrome（仅写 cadStore 供 G5）；VP-14 触屏 pinch 未实现（触控板 pinch→wheel 可用）——报告把它们记为已修需限定 | 报告口径改为"hover 事件已提供，读数由 G5 呈现"；触摸手势列入未覆盖项或后续 WP |
| P2-8 | `engine/index.ts:15-16/77` | 公共 barrel 导出 `resetSharedSceneManagerForTests` / `getSharedRendererFactoryCalls` / `createDefaultRendererFactory`，生产面混入测试辅助 | 收进 `__tests__` 专用入口或加 `@internal` 约定 |
| P2-9 | `sharedSceneManager.ts:41-46`、`SceneManager.ts:135-154/358-371` | "引用计数单例"只验证了单消费者：复用期间 `attach(newContainer)` 不会 unobserve 旧容器（ResizeObserver 持有旧 DOM），并发两个消费者会互相搬移 canvas、共享 scene 且 dispose 会遍历释放对方资源 | 明确"单消费者"契约并加断言；`attach` 前先 `teardownResizeHandling`，`release` 走 `detach` |
| P2-10 | `ViewportEngine.ts:1163-1183`、`Viewport3D.tsx:192-201`、`Picker.ts:195-207` | 框选：面按面心近似（背面也会命中）；面是"替换"、边是"累加"，语义不一致；`filter=all` 时面永远优先，边实际必须先切过滤才可点选 | 文档化语义；统一加/替换策略；边拾取可加"最近边优先"或遮挡测试 |
| P2-11 | `REPORT.md` §0/§6/§9/§10.7 + `docs/evidence/gui_waves/WP-G3/logs/inventory.txt` | 报告轻微不精确：总行数 9,006 vs 实测 9,054；§9 门禁快照已被并行修复（现 518/518 全绿、tsc 0）；§10.7 的 G2 类型冲突已不存在但缺 `zoomIn/Out`；§6"rAF 不写 store"措辞不精确；§2 VP-3/14 口径过宽 | 交付报告追加一行"审查期复核更新"，修正数字与口径（不影响交付物本身） |

---

## ⑤ 集成风险（审查期 W4 集成已落地，按当前工作树核对）

1. **G1 挂载（已落地，兼容）**：`layout/AppShell.tsx:31/118` → `integration/WorkbenchViewport.tsx:19/43` 挂载 `<Viewport3D onReady={handleReady}/>`；外层 `main.relative flex-1` + 两级 `relative/flex-1` 容器给出确定高度，满足组件 `h-full` 契约。当前全仓仅此一处 `<Viewport3D>` 挂载（`grep` 证实），**单一上下文前提成立**。
   - 风险：`WorkbenchViewport.tsx:32-34` 的 `handleReady(null)` 直接 return，而 `commands/host.ts:180-209` 的 `setCommandHost` 不能靠 `undefined` 清空单键 ⇒ 视口卸载后命令层仍持有已 dispose 引擎的 host（方法有 disposed 守卫，多为空转，但 availability 会撒谎）。建议 W4 在 null 分支 `setCommandHost(null)`（会连同其它 WP 的 host 一起清，需协调）或给 host 增加 per-key 清理。
2. **G2 命令接线**：`hostAdapter` 结构上已与当前 `commands/host.ts:44-68` 兼容（`setSection/startMeasure/getState` 均在；`Partial<>` 允许缺 `zoomIn/Out`），`setCommandHost` 调用点正确；**唯一缺口是 P1-3 的 `zoomIn/zoomOut`**。`view.display.cycle` 依赖 `getState().displayStyle`、`viewcube.toggle` 依赖 `getState().viewCubeVisible`，G3 均已提供，词汇表映射（`edges/wire`）正确。
3. **旧组件删除时机**：`components/Viewport3D.tsx` 仍是**自带 `new WebGLRenderer`（:159）的第二套实现**，当前已无 import（不会挂载），但文件保留。删除前必须确认：(a) 新视口在真实浏览器/构建产物中渲染正常（G7）；(b) `App.test.tsx:15` / `AppShell.test.tsx:16` 的旧 mock 路径已无引用；(c) `dist` 已重建且 manifest 更新。**任何"新旧同时挂载"都会破坏单上下文**，切换必须原子。
4. **HUD 与 G2 命令行重叠（视觉）**：`ViewportHUD.tsx:227` 的底部工具栏（bottom-2 left-2）与 `integration/WorkbenchViewport.tsx:46-50` 的命令行（bottom-1 left-1, z-20, 宽至 560px）同占左下角，会互相遮挡。需要 W4 调整垂直偏移（如命令行上移或 HUD 工具栏让位），否则"视口 chrome"验收观感不达标。
5. **StrictMode 与 G-6 运行时探针**：`main.tsx:17` StrictMode 在 dev 下会顺序创建 2 个 renderer（探针 A），生产构建 1 个。G7 若用 `pnpm dev` 做运行期计数会误判；**必须用 `vite build` 后的 dist / 打包 exe 复测**，或让探针统计"存活上下文数"而非创建次数。
6. **sectionCutZ 旧字段**：新外壳已无写入者，单向镜像实际为惰性代码；G1/G7 集成完成后可按报告 §8.8 删除，删除时同步移除 `Viewport3D.tsx:236-243/308-312` 两处镜像即可，无其它引用。
7. **构建/离线**：G3 未改 `dist` 与 `prebuilt.integrity.sha256`；00:04 的重建属 W4。G7 最终出包时必须重新 `pnpm build` + 重生成 manifest + 重编 `aether-app`，否则 Rust `build.rs` 指纹会 fail（OFF-3）。

---

## ⑥ 结论

WP-G3 的引擎层质量**高于本轮预期**：单上下文、按需渲染、dispose、DPR、相机/拾取数学与 four-tier 显示样式均有可复现的数值证据；101 条新测试确实覆盖引擎逻辑而非只做组件快照；写域纪律干净（零依赖、零外链、零硬编码色、cadStore 零改动）。"每次 hover 重建 WebGL 场景"（VP-1）这一最高风险根因已被结构性消除，且拥有专门的回归断言。

判定 **有条件通过（0 P0 / 3 P1 / 11 P2）**。三项 P1 中，P1-1（live 模式假降级警告）与 P1-2（Esc 提交测量 + 无清除入口）是用户可见且与项目"诚实展示"原则冲突的问题，**必须在 G7 验收前修复**；P1-3 是 G2 接线缺口，约 10 行即可补齐。P2 项建议在 W4 集成窗口内顺手处理 P2-2/P2-3/P2-4/P2-5（共约数十行），其余记录为已知限制或后续 WP。

未发现需要打回重做的 P0 缺陷；本交付可以进入 W4 集成与 G7 真机复测阶段，前提是上述 P1 修复完成并在真实 GPU（非 jsdom）上复跑单上下文/帧率/缩放的运行期探针。

---

## ⑦ 修复后复审（追加章节；①–⑥ 原判定保留不改）

- 复审时间：2026-12-09 02:13 – 02:25（Asia/Shanghai）
- 复核树：**HEAD `4cb334e`**（本轮只做前端只读验证：`tsc --noEmit` + 定向 `vitest`；按指示未跑 `build`/`cargo`，三构建门禁由 Lead 在后台跑）
- 复核对象：P1-1（假降级警告）、P1-2（Esc/测量语义）、P1-3（`zoomIn/zoomOut` 宿主）+ 键位重映射（1..7 / P / ⇧P）
- 溯源说明：`4cb334e` 本体 diff **不含视口文件**（只动 G4/G6）；视口 P1 修复随 `fb806e1`（00:25，集成提交）入库，键位修复在 `4b1a552`/`479bb83`。当前 HEAD 树已包含全部修复，验证以该树为准（建议交付记录更正归属）。

### ⑦.1 门禁复跑

| 项 | 命令 | 结果 |
|---|---|---|
| 类型 | `pnpm --dir apps/workbench-ui exec tsc --noEmit` | **exit 0，0 条错误** |
| 定向单测（视口+lib+shortcuts） | `vitest run src/features/viewport src/lib src/shortcuts` | **17 files / 115 tests 全绿**（视口自身仍 15 files / 101 tests） |
| 定向单测（G2 命令层） | `vitest run src/commands` | **7 files / 53 tests 全绿** |
| 修复回归测试 | grep 测试文件 | ⚠️ 视口测试数仍为 101，**三项修复均无新增回归用例**（仅键位断言在既有 `viewportCommands.test.ts` 内更新） |

### ⑦.2 逐项关闭判定

| 原 P1 | 判定 | 证据（代码 + 运行时探针） |
|---|---|---|
| **P1-1 假降级警告** | ✅ **可关闭** | `Viewport3D.tsx:125-128` 现要求 `decodedStepIndex !== activeStepIndex` 才提示；探针 A：无 step→无提示（A1）；有 step 但无 decoded→提示"网格走二进制端点；当前为 JSON 兜底。"（A2）；**已持 active step 的 decoded 包→提示消失**（A3）。`cadStore.ts:503-504` 保证 mesh 与 stepIndex 同写同清，索引比较等价于"本步确有 decoded 包"，逻辑自洽 |
| **P1-2 Esc 提交测量** | ⚠️ **部分关闭（Esc/距离已修，整项因新增角度回归不可关闭）** | ✅ `cancelMeasurementDraft` 改为纯丢弃（`ViewportEngine.ts:1271-1278`）；探针：1 点 + Esc → 0 条且不再 commit（E1/E2），2 点已提交后 Esc 仍 1 条（B3）。✅ `handleMeasureClick:1215-1218` 第 2 点即提交距离，探针 E3：2 次点击 → 立即 1 条 `≈18.18/24.24mm · 网格精度`。❌ 但角度交互被顺带打断，见 **P1-N1** |
| **P1-3 zoom 宿主缺口** | ⚠️ **部分关闭（相机参数已驱动，但画面不重绘）** | ✅ `hostAdapter.ts:70-71/117-118` 已实现 `zoomIn/zoomOut`（0.8/1.25）；探针 C：半径 250→200→250，`ratioIn=0.8000`、`ratioOut=1.2500` 精确。❌ 调用后 `manual.pending()=0`、`renderCalls` 不变（对照 `fit()` 后 pending=1）⇒ **没有 invalidate，视口不重绘**，见 **P1-N2** |
| **键位一致性（顺带）** | ✅ **无行为回归（静态+单测核对）** | 1..7 顺序与 `03_industrial_cad_ux_patterns.md` §2.3 表一致（`1 2 3 4`=前/上/右/等轴测，`5 6 7`=后/左/下），与 G2 `shortcuts/keys.ts:379-390` 逐键一致；G3 元数据已同步（`viewportCommands.ts:198-216`）；plain `p`→null 交 G2 `model.pattern`（`commands/catalog.ts:807`），`⇧P` 为视口局部投影（无 G2 冲突绑定）；HUD/右键提示已改 `⇧P`（`ViewportHUD.tsx:164/337-338`、`viewportCommands.ts:359`）；全仓无旧顺序断言/提示残留（grep）；无 G3↔G2 双触发：G3 `preventDefault()` 后 G2 window 监听因 `defaultPrevented` 直接跳过（`shortcuts/useShortcuts.ts:151`，且该守卫有测试 `useShortcuts.test.tsx:63`） |

### ⑦.3 本轮新发现（修复引入/遗留）

| # | 级别 | 位置 | 影响 | 修法 |
|---|---|---|---|---|
| **P1-N1** | **P1（建议 freeze 前修）** | `ViewportEngine.ts:1205-1222`（2 点即清空草稿；`:1219` 的 3 点分支不可达）、`:1252-1263`（角度分支不可达）、`:1224-1236`（`renderMeasurePreview` 已成死代码）；文案 `ToolRegistry.ts:42`、`types.ts:332`、`ViewportHUD.tsx:299` | **"第 3 点=角度" 提示与实现矛盾**：探针 D 在干净引擎连点 3 次只产生 1 条距离记录（无角度）；用户按 HUD/tooltip 操作无法测角度，属"承诺功能不存在"的诚实性问题，且留下死代码 | 二选一：(a) 恢复角度流程——2 点只预览、第 3 点提交角度，距离用 Enter/双击/按钮提交；(b) 最小诚实方案——删除"3 点=角度"三处文案与 3 点/角度/预览死代码，明确"当前仅距离测量" |
| **P1-N2** | **P1（1 行修复）** | `hostAdapter.ts:117-118` | `zoomIn/zoomOut` 只改相机参数、**不触发 `invalidate()`**（探针 C：pending=0、renderCalls 不变）⇒ palette/快捷键触发的缩放画面不动，直到下一次鼠标事件才刷新（HUD 统计同样陈旧） | 在 `zoomIn/zoomOut` 内加 `engine.manager.invalidate()`（或在引擎加 `zoomBy()` 封装并在其中 invalidate）；建议顺带断言"缩放后请求 1 帧" |
| P2-N1 | P2 | 视口测试集（仍 101 条） | 三项修复无回归测试：警告条件、Esc 不提交、2 点提交、zoom 半径+重绘均只能靠本次临时探针复现，后续改动易回归 | 增补 4 条引擎/HUD 单测（探针已给出最小复现） |
| P2-N2 | P2 | 提交记录 | `4cb334e` 未含视口修复，实际在 `fb806e1`/`4b1a552`/`479bb83`；交付/审查记录若沿用会误导追溯 | 在集成记录中更正归属（不影响验收结论） |
| P2-N3 | P2 | `⇧P` | 投影快捷键只在视口聚焦时生效（G2 未绑定 `shift+p`，03 未规定投影键）；HUD/菜单显示为全局样式的 `⇧P`，未注明"视口聚焦时" | 文案补"（视口聚焦）"或由 G2 统一注册该键 |
| P2-N4 | P2 | G3 local + G2 global 同键（1..7/X/W/V/F） | 目前靠"G3 `preventDefault` + G2 `defaultPrevented` 守卫"防双触发（逻辑正确、有单元佐证），但无集成级回归测试；若将来 G3 改成不 preventDefault 或 G2 改捕获阶段，会变双触发（X/W/V 非幂等） | 加 1 条集成测试：视口聚焦时按 `X`/`W`/`1` 各只派发一次 |

### ⑦.4 复审结论（不改 ①–⑥）

- **P1-1：关闭**（真降级才提示，修复正确、可复现）。
- **P1-2：不关闭**——Esc 不再提交、距离即时提交均已达成；但新增 **P1-N1 角度提示/实现矛盾**，须修（最小方案：删 3 点文案+死代码）。
- **P1-3：不关闭**——`zoomIn/Out` 已确实驱动相机（0.8/1.25 精确），但缺 `invalidate()` 导致不重绘，加 **P1-N2** 一行修复后可关闭。
- **键位改动：无行为回归**（与 03/G2 一致、无双触发、无陈旧提示/断言）；余 4 条 P2 记录。
- 维持原判定 **有条件通过**；新增 2 条 P1（均小改，建议 freeze 前与三构建门禁一并复跑后关闭）。本轮未复跑 `build`/`cargo`，最终以 Lead 后台三构建门禁 + G7 真机探针为准。
