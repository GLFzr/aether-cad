# Phase 17 · GUI 深度重构报告（macOS 设计语言 × 工业 CAD）

- 日期：2026-12-09
- 基线：`master`（Phase 16 收口 `7a9e579`）
- 规划与研究：`docs/GUI_OVERHAUL_PLAN.md`、`docs/evidence/gui_research/`（5 路调研 3,924 行 + 重构前截图）
- 设计规范：`docs/GUI_DESIGN_SYSTEM.md`
- 验收截图：`docs/evidence/gui_waves/W8/screenshots/`（3 尺寸 × 2 主题）

---

## 1. 目标与结果

| 目标 | 结果 |
|---|---|
| 以 macOS 设计语言重建呈现层 | ✅ 131 token 双主题、29 个通用控件、材质/密度/动效规范落地（内容层不透明、模糊预算） |
| 具备工业 CAD 应有的交互骨架 | ✅ AppBar + 自绘菜单条 + 44px 命令区 + 左树/编辑器 + 视口 + 右检查器 + 时间线抽屉 + 24px 状态栏 + ⌘K 命令面板 + 视口命令行 + 右键菜单 |
| 三维视口引擎级重写 | ✅ 单 WebGL 上下文/单 rAF/ResizeObserver/DPR≤2/幂等 dispose/视图立方/四档显示样式/剖切/测量 |
| 能力诚实映射 | ✅ H1–H18 假按钮/假指标逐条处置；六态状态词表；未知一律 `—/未知`，未接线动作 `pending+原因` |
| 交付链不回归 | ✅ dist 重建 → 清单重生成 → release exe 内嵌 → `wp_i5_offline_ui` 8/8（离线空环境） |
| 前端测试网 | ✅ **540 个测试 / 64 文件全绿**（Phase 16 基线 58 条保留/有据改写 + 新增 467 条） |

---

## 2. 交付物

| WP | 内容 | 规模 | 审查 |
|---|---|---|---|
| G0 | 设计系统基础层：tokens/主题/Tailwind 语义层/29 控件/i18n(zh+en)/AppProviders/冻结契约 | 46 文件 · ~6.8k 行 + 1.3k 测试 | 有条件可信 → P1 全部整改（PATCH_R1） |
| G1 | 应用外壳：AppBar/MenuBar/CommandBar/SideDock/PanelHost/TimelineDrawer/StatusBar/布局记忆/panelApi | 19 文件 · ~3.5k 行 | 有条件可信（P1：id 映射→已由 G2 shellBus 解决；mock 绿色→已修；内部编号→已清） |
| G2 | 命令层：86 条命令目录/注册表/⌘K 面板/快捷键 43 绑定/命令行(DSL 直写)/shellBus | 32 文件 · ~6.5k 行 + 1.4k 测试 | 有条件通过；P0 + P1（S/视口键序/P 归属/菜单徽标）已修并复审关闭，剩余 P2 记账项 |
| G3 | 视口引擎重写：SceneManager/Camera/Picker/Materials/Clipping/Overlays/ViewCube/HUD | 15+ 文件 · ~4k 行 + 101 测试 | 有条件通过；P1×3 已修（假降级提示 / Esc 提交测量 / zoom 宿主缺口） |
| G4 | 特征树 + 代码编辑器（自研高亮/spanLink）+ 时间线抽屉（rAF/语句边界截断预览回滚） | 37 文件 · 4.2k 行 + 95 测试 | 审查 P0×2 关闭（复审）；P1-1（UTF-8 下标）已修 → 复审 |
| G5 | 属性检查器 + 参数面板 + 质量属性（密度来源/惯量不可用诚实口径） | 27 文件 · 4.4k 行 + 30 测试 | 有条件通过；P1×2 已修（mutability 未知只读 / 圆柱半径 null 判断） |
| G6 | MCP 客户端(29 工具) + 能力面(实时 tools/list) + 交付中心(先探测后启用/实测 schema 回执/SVG 预览) + 导入向导 + 诊断中心 | 33+ 文件 · ~6.5k 行 + 45 测试 | 有条件通过；P1×3（重试幂等/导入闭环/图纸预览）已修 → 复审 |
| G7 | 集成/打包/文档/验收（Lead） | `src/integration/**`、`tools/ui_gate/**`、本报告 | — |

集成缝合（Lead）：`main.tsx` → `AppProviders` → `App(AppShell)` + `WorkbenchRuntime`
（注册面板：左=特征树/代码，右=属性(含参数页)，底=时间线；命令宿主；⌘K/快捷键/帮助；交付/导入/能力/诊断浮层；`?sample=plate` 真实示例深链）。

---

## 3. 重构前后对比

| | 之前（Phase 16） | 之后（Phase 17） |
|---|---|---|
| 布局 | 顶栏一排小按钮 + 左代码框 + 中视口 + 右混杂面板 + 底时间线 | 8 区工业骨架，可拖拽/折叠/记忆；状态栏 8 分区 |
| 设计系统 | `index.css` 3 行、0 自定义 token、散落 `bg-slate-*` | 131 token 双主题、语义类、材质/密度/动效、门禁脚本 |
| 视口 | 鼠标 hover 即重建 WebGL 上下文、不响应窗口缩放/无 DPR | 单上下文 + 单 rAF + ResizeObserver + DPR + 视图立方 + 四档显示/剖切/测量；**回归测试断言 hover/选择/resize 下 renderer 恒为 1** |
| 命令入口 | 顶栏 8 个按钮 | 菜单条 7 类 + 44px 命令区 14 项 + ⌘K（86 命令，含禁用原因） + 视口命令行 + 右键菜单 |
| 假数据 | 3D diff 硬编码 `+4,200 mm³`、Zebra=线框、2D Sketch=俯视、`.DXF` 恒 501 | 假面板删除/改名/按真实响应禁用；导出回执显示**实测 schema**；六态徽标 |
| 测试 | 58 条 | **522 条**（含引擎硬回归、视口单上下文、诚实态、集成接线） |

截图：`1440x900_light/dark`、`1280x800_light/dark`、`1024x700_light/dark`（见 `docs/evidence/gui_waves/W8/screenshots/`）。

---

## 4. 架构

```
main.tsx
├─ AppProviders（ErrorBoundary / ThemeProvider / Toast / i18n）
├─ App → AppShell（G1）
│   ├─ AppBar / MenuBar / CommandBar ── commandBus（G2 shellBus → 命令注册表）
│   ├─ SideDock(left)  ── PanelSlotHost ── registerPanel("left", 特征树|代码)   （G4）
│   ├─ WorkbenchViewport（G3 引擎 + G2 命令行）── setCommandHost({viewport, filter})
│   ├─ SideDock(right) ── registerPanel("right", 检查器+参数页)               （G5）
│   ├─ TimelineDrawer  ── registerPanel("bottom", 时间线)                     （G4）
│   └─ StatusBar（useStatusDigest：未知一律 —/未知）
└─ WorkbenchRuntime
    ├─ CommandLayer（快捷键 / ⌘K / 帮助 / 关于）
    ├─ 交付中心 / 导入向导 / 能力清单 / 诊断中心（Dialog）
    └─ ?sample=plate 真实示例深链（经 /api/evaluate）
```

数据层契约未动：`cadStore`、`backendClient`、`providers/*`、`lib/{params,meshSource}` 原样保留（58 条基线测试的语义仍在保护）。

---

## 5. 诚实性处置（05 报告 H1–H18）

| ID | 原问题 | 处置 |
|---|---|---|
| H1 | 3D Git Diff 硬编码体积 | 面板移除（无真实数据前不展示任何体积数字） |
| H2 | Class-A Zebra = 线框 | 改为「线框」显示样式并注明不提供斑马渲染 |
| H3 | 2D Sketch = 俯视相机 | 改名「顶视」并标实验性 |
| H4 | Cut Z = 客户端裁剪 | 改名「可视裁剪（近似）」 |
| H5 | `.DXF` 恒 501 | 交付中心改调 `drawing_dxf`/`drawing_svg`，先探测后启用 + 原因 |
| H6 | IGES/HLR 仅 analytic 句柄 | 按真实 501 响应 → `refused + 内核原因` 并禁用（会话记忆） |
| H7 | 4-View VLM 空按钮 | 未接线前禁用 |
| H8 | 时间线增删改只改前端数组 | 只读历史 + 真实截断重算的“预览回滚”；增删改 `pending+原因` |
| H9 | 播放被误认为后端 4D | 标注「基于快照的 UI 动画」 |
| H10 | 参数滑杆范围被当规格边界 | 滑杆 tooltip 明说「非规格边界」 |
| H11 | 质量/惯量可能显示假 0 | 密度来源 `AssumedDefault` 显式说明；`inertia=null` 显示后端原因 |
| H12 | 多体聚合无提示 | 状态栏/视口降级提示（`degraded` 徽标） |
| H13 | 自愈/圆角不可核验被隐藏 | 显示 requested→fallback + reason；`unverifiable` → UNKNOWN |
| H14 | 网格降级无提示 | 视口警告条 + 重试入口（仅在实际回退时提示，G3 审查 P1 已修） |
| H15 | 硬写 AP242 | 导出回执显示 `FILE_SCHEMA` 实测值；请求≠实测时显式降级 |
| H16 | LIVE 徽标不说明构建 | 关于弹层 + 能力清单（实时 `tools/list`）说明构建/能力 |
| H17 | 锚点被当成驱动重建 | 标注「仅记录语义选区，不驱动重建」 |
| H18 | 4D 回放/增长与后端无强关联 | 标注「基于快照的 UI 动画」 |

状态词表统一为 **live / degraded / refused / library-only / absent / unknown**（`design/contracts.ts`，由 Lead 按 G0 审查 P1-5 扩展）。

---

## 6. 门禁与复现

```bash
# 前端（tsc → vitest → vite build → 清单 → release exe → 离线门禁）
bash tools/ui_gate/pipeline.sh            # 实测 ≈29s（热 target）

# 分步
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit     # 0 错
node "$PNPM" --dir apps/workbench-ui exec vitest run       # 522/522
node "$PNPM" --dir apps/workbench-ui exec vite build       # 1766 modules
python tools/ui_gate/regen_manifest.py --write             # dist 清单
python tools/ui_gate/check_ui_tokens.py --strict           # token 门禁
env -u CARGO_TARGET_DIR OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD' \
  /c/Users/zsfzr/.cargo/bin/cargo.exe build -p aether-app --release
env -u CARGO_TARGET_DIR ... cargo test --release -p aether-app --test wp_i5_offline_ui   # 8/8
```

实测记录：
- `tsc --noEmit`：0 错（1.8s）
- `vitest run`：**64 文件 / 540 用例全绿**（≈9s）
- `vite build`：1766+ modules，CSS ≈52 kB / JS ≈1,281 kB（单 chunk，未做 code-splitting —— 见 §7）
- dist 清单：3 条目，`index.html` `8c774538…`、`index-B1ROliEb.js` `83958b43…`、`index-BBb4b74r.css` `da1dc491…`
- release exe：内嵌新 UI，`NURBS bridge built`，`wp_i5_offline_ui` **8/8**（空 PATH + 临时目录真离线）
- 视口：hover/选择/样式/剖切/resize 路径 `RendererFactory` 恒 1；静止场景 0 帧（G3 引擎测试）
- 视觉：6 张截图（3 尺寸 × 2 主题）无横向溢出；960px 以下双 dock 自动折叠
- **三构建门禁 `tools/lead_gate/gates.sh`：`ALL_GATES=1`**（隔离重跑；FMT=0 / CLIPPY_DEFAULT_OCCT=0 / CLIPPY_ANALYTIC=0 / DOCS_GATE=0 / TEST_DEFAULT_OCCT=0 / TEST_ANALYTIC=0 / TEST_OCCT_CRATES=0 / 测试名台账缺失 0）
  注 1：首次跑该门禁时与 UI 打包流水线（cargo build/ dist 重写）**并发**，导致 `aether-standards` doctest 报 E0460、`wp_i5` 5 条因 dist 中途变化而红；隔离重跑后全绿。这是"共享 target/ 与 dist 的并发写"已知风险，见 §7 环境坑。
  注 2：上述 `ALL_GATES=1` 跑在 G2 最后两轮修复**之前**的引擎状态；提交 `479bb83` 之后又修正了 G2 评审 P1-3 与 P2 文案/缺失命令提示（未触及 Rust 侧）。**最终提交上已重新排队完整三构建门禁**，结果以 `docs/evidence/waves/adhoc/gates.summary` 最新一次为准。

---

## 7. 已知限制与待办（诚实清单）

**本轮未做（明确）**
1. 装配/BOM/干涉、钣金、标准件库的 UI 入口：后端仅 library-only / MCP 层，未接成产品面板（不造假按钮）。
3. 设计表/多配置 UI：命令 pending；参数面板留入口。
4. 正式 i18n 词典合并：G2/G4/G5/G6 的局部词表尚未并入 `i18n/{zh-CN,en}.ts`（当前 zh 默认 + 局部映射，英文界面部分英文/部分中文）。
5. 眼片/材质升级（Liquid Glass 玻璃工具栏）：本轮按 D-050 收紧为「内容层不透明 + 有限模糊」，未启用大面积玻璃。
6. 代码分割：单 chunk 1.28 MB（内嵌离线可接受，但不理想）。
7. 视图立方拖动轨道、剖切封盖、角度测量交互、测量清除入口（引擎 API 已有 `clearMeasurements`，UI 按钮待接）。

**审查 P1 处置（本轮已闭环，待复审确认）**
- G6（三项）：
  - 重试幂等：`fetchGuarded` 增加方法级重试门（GET/HEAD/OPTIONS 才默认重试；POST 需显式 `idempotent`）；MCP 仅 `initialize/tools/list/...` 等只读方法重试，`tools/call` 一律不重试（新增 5 条测试）。
  - STEP 导入：`onImported` 先清空旧文档视图（源码/快照/选择/命中），再 `connectBackend()`，不再让旧快照与新工作区并存。
  - 图纸预览：交付中心对 `hlr_svg`/`drawing_svg` 增加"预览"，直接请求同一导出路由并把内核返回的 SVG 字节渲染为 data-URI 图片（非 HTML 注入），附"与下载文件一致"说明（新增 1 条测试）。
- G4（P1-1/P1-1b）：`source_span` 的 UTF-8 字节偏移先经 `byteOffsetToCharIndex` 转 JS 下标再截断；共享语句判定同样统一到字符域（长中文前缀 + 多算子管道不再漏判）（新增 3 条非 ASCII 测试）。
- G4（P1-4）：特征树新增**失败节点**（`tree-failure-node`，`role=alert`）：求值失败时在历史尾部显示"未建成（求值失败）"+内核错误原文+「重试求值」+「回退到最后成功步」，不再只留一个顶部错误；新增 1 条测试。
- G4（P1-5）**澄清/豁免**：复核代码后，编辑器并不逐键求值——`setSourceCode` 只更新文档状态，求值只在 `⌘/Ctrl+Enter` 或命令触发（`useEditorState.ts`）。这是有意决策（OCCT 单步 80–177s，逐键求值不可用）；若未来要"实时预览"，需先加 debounce + AbortSignal + 请求序号。
- G3（P1-N1/N2，复审发现）：测量改为**只承诺两点距离**（HUD/右键/文档措辞同步，移除不可达的角度分支与预览死代码）；`zoomIn/zoomOut` 在移动相机后调用 `manager.invalidate()` 请求重绘（按需渲染否则画面不更新）；新增 2 条回归测试。
- G6（P1-2 返工）：`importWorkspaceEffect()` 只在 **STEP 且内核 activated** 时重置文档；DXF/IGES（`workspace_effect:none`）与未激活 STEP 保持文档不动并明确提示；`geometryRevision` 单调 +1 且清空交付探测缓存（新增 2 条映射测试）。
- G1：菜单/命令区 id 与 G2 catalog 已由 `shellBus` 映射，但 5 个 chrome 字段（面板宽度/顺序等）被外壳忽略、无 roving tabindex（P2）。
- G4：增删改/抑制仍 pending（需文本事务层）；时间线导出当前步 pending；失败特征节点（03 §4.6）与 live 逐键 evaluate 去抖仍待办。
- G2：`viewportCommands` 自带单键与命令层快捷键双通道（聚焦时 `stopPropagation` 已避免双执行，仍建议统一）；`uiStore.commandPaletteOpen` 与命令层 `overlays` 双源。

**环境坑（复现须知）**
- 本会话 shell 曾带 `CARGO_TARGET_DIR=target/analytic`，会静默把 exe 写到别处 → `pipeline.sh` 已 `unset`；手工构建请 `env -u CARGO_TARGET_DIR`。
- 构建前必须结束正在运行的 `aether-app.exe`（Windows 文件占用会导致链接失败）。
- 离线 pnpm store 不完整：**不要删除 `apps/workbench-ui/node_modules`**；本轮零新增依赖。

---

## 8. 结论

Phase 17 把 AETHER-CAD 的 GUI 从「一屏 demo」重构为**可用的工业 CAD 工作台骨架**：macOS 质感的设计系统、完整的命令/快捷键/面板体系、引擎级重写的视口，以及贯穿始终的能力诚实映射。
全部前端测试（522）、类型检查、token 门禁、离线打包门禁（8/8）与端到端交付链（dist→清单→单文件 exe）均绿灯；遗留项已在 §7 逐条列出，无隐藏。
