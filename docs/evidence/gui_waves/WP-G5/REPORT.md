# WP-G5 · 属性检查器 / 参数面板 / 质量属性 — 交付报告

| 项 | 值 |
|---|---|
| 工作包 | WP-G5（Phase 17 GUI 深度重构 · W3） |
| 状态 | **实现完成，G5 自带 30/30 测试绿；G5 文件 `tsc` 0 错**（全树 `tsc` 红仅因并行 WP-G1/G3/G4/G6 文件尚未收敛，见 §7） |
| 日期 | 2026-12-08 |
| 基线 | `master@5a948c9`（G0 已提交；本 WP 未 commit） |
| 写域 | `apps/workbench-ui/src/features/{inspector,params}/**`、`src/lib/{paramFormat,measureFormat,uiText}.ts`、`docs/evidence/gui_waves/WP-G5/**` |
| 依据 | `docs/GUI_OVERHAUL_PLAN.md` §3/§4/§5/§7；`gui_research/03` §5（三段式/参数行/mutability 三态）；`gui_research/05` §6.2 H10/H11 + §6.3；`gui_waves/WP-G0/REPORT.md`（primitives barrel、`NumberFormatSpec`、i18n `t/useT`） |
| 规模 | 27 个文件 / **4,359 行**（源码 3,561 行 + 测试 586 行 + fixtures 212 行）；新增测试 **30 条**（要求 ≥12） |
| 旧资产 | `components/AutoParamPanel.tsx` **未删、未改**（由 Lead 决定集成时替换，plan §6） |

---

## 0. 摘要（给 Lead 的 8 行）

1. **两个可直接挂载的面板**：`<InspectorPanel/>`（右侧 dock；三段式 + 质量属性）与 `<ParamsPanel/>`（参数网格，替换 `AutoParamPanel` 的候选）。均提供 `embedded` 模式，因为 G1 的 `PanelSlotHost` 规定「dock 拥有唯一标题行，feature 面板裸渲染」。
2. **面/边/特征元数据全部来自契约**：`FaceMetadataContract` / `EdgeMetadataContract` / `ConstructiveStepSnapshot`；未知字段一律 `不可用（原因）`（零法向、缺半径、缺面积、缺质量通道各有专门文案），**没有一处把未知渲染成 0**。
3. **参数行工业规格**：label + 参数名 + `NumberInput`（2 位小数 + 单位）+ 公差（`±0.02` / `+0.02 / −0.01`，无公差则不显示）+ 滑杆（**tooltip 明写「滑杆范围（非规格边界）」**）+ `mutability_kind` 三态徽标（点击就地解释）+ 越界就地报错（不提交）。
4. **编辑事务**：`updateParameterValue`（唯一模型写入口）；滑杆拖动 ≥120 ms debounce 合并、松手/键盘抬起立即 flush → **一次重建**；`pendingBackendSync` 时行内 + 面板「重建中…」；`lastError` 显示原始原因 + 重试。
5. **质量/惯量/密度的诚实口径**：数据源 = `steps[activeStepIndex]`；`density_source=AssumedDefault` 渲染为 **degraded 药丸「假设默认 7850（未指定材料）」**；`inertia=null` 显示后端 `mass_property_note`（= `INERTIA_UNAVAILABLE_REASON`），绝不填 0 矩阵；**快照缺失整块 Skeleton「评估中…」**。
6. **契约缺口被显式处理而非绕过**：TS 镜像 `types/contracts.ts` 尚未声明 WP-D1 质量通道（Rust 侧已有，`aether-contracts/src/lib.rs:605-668`），G5 用**只读防御性 reader**（`snapshotExtras.ts`）读真实 payload 键；`types/contracts.ts` 未改动。
7. **参数可变性后端现状（N4）**：`ast.rs:281` 把 `to_ui_parameters` 的 `mutability_kind` 硬编码为 `SingleParamRef`。G5 按 03 §5.3 处理：`DirectLiteral`/`SingleParamRef` 可编辑（后者带「谨慎」提示），`CompoundExpression` 只读——**当后端修正分类后 UI 自动变为真三态，无需改 UI**；这一点在 §⑧ 与行内解释中明说。
8. **0 新依赖、0 网络请求、0 改 dist**；`git diff` 对 `cadStore.ts / types/contracts.ts / lib/{params,format}.ts / api/** / AutoParamPanel.tsx / package.json` 为空（§7 证据）。

---

## ① 两面板结构图与文件清单

### 1.1 `<InspectorPanel/>`（右侧 dock 常驻）

```
┌ Panel: 属性检查器 (icon=PanelRight, actions=已选计数 Badge) ─────────────┐
│ [可选 Tabs] «属性»  «参数»          ← 仅传入 paramsSlot 时出现（IA 的"面/参数"页签）│
├──────────────────────────────────────────────────────────────────────────┤
│ ⚠ 重建中…属性元数据可能仍来自上一次评估结果。      （pendingBackendSync）│
│                                                                          │
│ ① 选择摘要  [n]                                                          │
│    面 F12 · 圆柱面 │ 2 个面 · 1 条边                                     │
│    总面积 650.50 mm² · 总长度 … / 来源 Fillet.3 等 3 个特征              │
│    类型分布: [平面 ×1] [圆柱面 ×1]   [凸性分布: 凹边 ×1]                 │
│    （stale id → "2 个已选对象…没有元数据（可能已重建）"）                │
│                                                                          │
│ ② 几何属性  [n]                                                          │
│    单选面 → FacePropertyGrid（表面类型/面积/质心/法向/包围盒×2/来源/内腔/半径）│
│    多选面 → 可点击行列表（aria-pressed，点击 = toggleSelectedFaceId 高亮）│
│    边     → EdgePropertyGrid（长度/中点/切向/二面角/凸性/相邻面）         │
│    多选边 → 可点击行列表（本地边选择通道）                                │
│    缺快照 → "不可用（活动步骤快照尚未返回…）"                            │
│                                                                          │
│ ③ 特征 / 来源                                                            │
│    provenance_feature → 命中步：op 类型 · L24–24 · 体积增量 · 耗时 · 水密│
│    healing_warning → StatusPill degraded「已降级：2.50 mm → 7.50 mm」+reason│
│    边选择时明说：EdgeMetadataContract 不含 provenance_feature（不猜来源）│
│                                                                          │
│ ④ 质量属性（当前步骤快照，只读）                                          │
│    体积 mm³ · cm³ │ 表面积 │ 质心 │ 包围盒                               │
│    质量 kg │ 密度 kg/m³ │ 密度来源（AssumedDefault → degraded 药丸）     │
│    惯量张量 3×3（kg·m²，科学计数）或 不可用（后端原因）                  │
│    质量精度 StatusPill live/degraded/unknown                             │
│    快照缺失 → Skeleton + role=status「评估中…」                          │
└──────────────────────────────────────────────────────────────────────────┘
```

### 1.2 `<ParamsPanel/>`（参数网格）

```
┌ Panel: 参数 ─────────────────────────────────────────────────────────────┐
│ 🔍 搜索参数（名称/标签/分组）                                             │
│ 🔒 显示单位 mm · °（只读，G7 接全局单位后可用）                           │
│ [设计表]（disabled，"G6 设计表接线后可用"） [重置]（disabled，"源码初值不可得"）│
│ 5 项 · 3 组 · 0 只读                                                      │
├──────────────────────────────────────────────────────────────────────────┤
│ ⚠ 重建中…（等待内核确认参数）  role=status                                │
│ [ErrorState] 参数重建失败：kernel exploded …  [重试]                     │
├──────────────────────────────────────────────────────────────────────────┤
│ ▾ Valve Body  [3]  [1 公差]                     （accordion，aria-expanded）│
│ ┌──────────────────────────────────────────────────────────────────────┐ │
│ │ body_length                     [ 120.00 mm ]  ← NumberInput（spinbutton）│
│ │ body_length · Valve Body        [=======o====] ← range（slider）      │ │
│ │ [引用（谨慎）] 滑杆范围 60.00–250.00 mm ⓘ  [±0.021]  [重建中…]       │ │
│ └──────────────────────────────────────────────────────────────────────┘ │
│ ▸ Main Bore (H7) …                                                       │
└──────────────────────────────────────────────────────────────────────────┘
```

### 1.3 文件清单（27 个）

| 文件 | 行数 | 用途 |
|---|---:|---|
| `src/lib/uiText.ts` | 49 | 双语内联文案 + locale 订阅（G0 字典冻结，不能加 key，见 §⑨） |
| `src/lib/paramFormat.ts` | 146 | 参数值/单位/公差/滑杆范围格式化、`isParamEditable`、越界判定 |
| `src/lib/measureFormat.ts` | 212 | `NumberFormatSpec` 常量（长度/面积/体积/质量/密度/角度/方向）+ 未知值策略 + 向量/包围盒/科学计数 |
| **params/** | | |
| `paramsSelectors.ts` | 130 | 分组/搜索/汇总（纯函数，React 无关） |
| `useParamDraft.ts` | 127 | 滑杆 draft + 120 ms debounce + flush（脏值回写唯一路径） |
| `ParamRow.tsx` | 300 | 单参数行（编辑/公差/滑杆/三态徽标/越界/重建中） |
| `ParamGroup.tsx` | 100 | 契约 group accordion（组头计数/只读/公差徽标） |
| `ParamToolbar.tsx` | 117 | 搜索 + 只读单位 + 设计表/重置 pending 按钮 |
| `MutabilityBadge.tsx` | 126 | `mutability_kind` 三态徽标 + 点击解释（role=note） |
| `ParamsPanel.tsx` | 179 | 面板编排 + EmptyState + pending/error/stale 状态 |
| `index.ts` | 36 | barrel（`ParamsPanel`、`paramControlTestId`、`paramPendingTestId`、selectors、hook） |
| `fixtures.ts` | 89 | 三态/公差测试夹具 |
| `ParamsPanel.test.tsx` | 227 | 13 条 |
| **inspector/** | | |
| `selectors.ts` | 239 | 活动快照/选中面边解析（missing 一等公民）/聚合/来源匹配/kind 归一化 |
| `snapshotExtras.ts` | 145 | WP-D1 质量通道防御性只读 reader（`density_source`/`mass_kg`/惯量/原因） |
| `store/selectionStore.ts` | 45 | 临时「边选择」本地 store（G3 viewportStore 落地后迁移，§⑨） |
| `InspectorSection.tsx` | 55 | h3 分区（aria-labelledby + 计数徽标） |
| `SelectionSummary.tsx` | 204 | ①选择摘要（计数/总面积/总长度/类型&凸性分布/来源/stale） |
| `FaceDetails.tsx` | 235 | ②面属性网格 + 多选行列表 + `FacePropertyGrid` |
| `EdgeDetails.tsx` | 201 | ②边属性网格 + 多选行列表 + `EdgePropertyGrid` |
| `FeatureProvenance.tsx` | 178 | ③来源步解析（op/行号/体积增量/耗时/水密/healing degraded） |
| `MassProperties.tsx` | 282 | ④体积/面积/质心/bbox/质量/密度来源/惯量/精度 + Skeleton |
| `InspectorPanel.tsx` | 269 | 面板编排、tabs（=`paramsSlot`）、pending、empty、选中高亮 seam |
| `labels.ts` | 107 | 契约枚举 zh/en 标签表（SurfaceKind/Convexity/OpKind/DensitySource/Accuracy） |
| `index.ts` | 79 | barrel（组件 + types + selectors + 标签表） |
| `fixtures.ts` | 123 | 面/边/快照/WP-D1 质量通道夹具 |
| `InspectorPanel.test.tsx` | 359 | 17 条 |
| **docs** | | |
| `docs/evidence/gui_waves/WP-G5/REPORT.md` | 本文件 | 交付报告 |
| `docs/evidence/gui_waves/WP-G5/logs/*.log` | — | tsc（全树 + G5 过滤 + 严格 unused）、vitest（G5 + 全树） |

---

## ② 字段来源表（每个字段 ← 契约/快照字段，含未知处理）

> 数据源只有两处：`cadStore.parameters`（`UiParameterContract[]`）与 `cadStore.steps[activeStepIndex]`（`ConstructiveStepSnapshot`）。**没有任何字段由 UI 推导/合成**（唯一例外是显示单位换算与 mm³↔cm³，均为 1:1 单位换算）。

### 2.1 面（`types/contracts.ts:41` `FaceMetadataContract`）

| UI 行 | 契约字段 | 显示（`NumberFormatSpec`） | 未知/缺失处理 |
|---|---|---|---|
| 表面类型 | `surface_kind` | `SurfaceTypeTag` → 平面/圆柱面/圆锥面/球面/环面/自由曲面（NURBS）；同时以 mono 显示原始枚举 | 非枚举值 → `未知表面类型（<raw>）`；空 → `未知表面类型` |
| 面积 | `area_mm2` | `AREA_SPEC`（2 位 + mm²） | 非有限 → `不可用（内核未返回该面面积）` |
| 质心 | `centroid_mm` | `X/Y/Z` 2 位 + mm | 非三元有限向量 → `不可用（内核未返回质心）` |
| 法向 | `normal` | `X/Y/Z` 3 位、无单位 | 零向量：平面 → `不可用（内核未返回有效法向（零向量））`；曲面 → `该曲面没有单一法向（内核返回零向量）` |
| 包围盒尺寸 | `bbox_min_mm`/`bbox_max_mm` | `120.00 × 80.00 × 50.00 mm` | 非法/负尺寸 → `不可用（内核未返回包围盒）` |
| 包围盒范围 | 同上 | `X…·Y…·Z… mm → X…·Y…·Z… mm` | 同上 |
| 来源特征 | `provenance_feature` | mono 文本 | 空 → `不可用（内核未返回来源特征）`；命中不到步 → 见 §③（不可用文案） |
| 内腔 | `is_inner_cavity` | 是/否（`common.yes/no`） | 契约必填 bool |
| 圆柱半径 | `cylinder_radius_mm?: number \| null` | `12.00 mm`，**仅在 `surface_kind=Cylinder` 或字段非 null 时显示** | 圆柱面但 null → `不可用（内核未返回圆柱半径）`（不隐藏） |

### 2.2 边（`types/contracts.ts:54` `EdgeMetadataContract`）

| UI 行 | 契约字段 | 显示 | 未知/缺失处理 |
|---|---|---|---|
| 长度 | `length_mm` | 2 位 + mm | 非有限 → `不可用（内核未返回边长）` |
| 中点 | `midpoint_mm` | `X/Y/Z` + mm | 非向量 → `不可用（内核未返回中点）` |
| 切向 | `tangent` | `X/Y/Z` 3 位 | 零向量 → `不可用（内核未返回有效切向（零向量））` |
| 二面角 | `dihedral_angle_deg` | 2 位 + `°` | 非有限 → `不可用（内核未返回二面角）` |
| 凸性 | `convexity` | 凸边/凹边/相切边/未分类 + 原始枚举 | 非枚举 → `未知凸性（<raw>）` |
| 相邻面 | `adjacent_face_ids` | `F2 · F5` | 空数组 → `不可用（内核未返回相邻面）`（不显示 "0 个"） |
| 来源特征 | **契约无此字段** | — | 面板明说 "EdgeMetadataContract 不含 provenance_feature"，不猜 |

### 2.3 质量属性（`ConstructiveStepSnapshot`，`types/contracts.ts:82` + Rust WP-D1 通道）

| UI 行 | 来源字段 | 显示 | 未知/缺失处理 |
|---|---|---|---|
| 体积 | `volume_after_mm3` | **mm³ + cm³ 双单位**（1 cm³ = 1000 mm³） | 非有限 → `不可用（内核未返回体积）` |
| 表面积 | `surface_area_mm2` | 2 位 + mm² | 非有限 → `不可用（内核未返回表面积）` |
| 质心 | `center_of_mass_mm` | `X/Y/Z` + mm | 非向量 → `不可用（内核未返回质心）` |
| 包围盒 | `bbox_min_mm`/`bbox_max_mm` | 三边尺寸 mm | 非法 → `不可用（内核未返回包围盒）` |
| 质量 | `mass_kg`（Rust `lib.rs:615`，TS 镜像未声明） | 4 位 + kg | 缺失 → `不可用（mass_property_note 原文 ‖ 该快照未携带质量属性（WP-D1 质量通道未返回））` |
| 密度 | `density_kg_m3`（`lib.rs:611`） | 整数 + kg/m³ | 缺失 → `不可用（note ‖ 该快照未携带密度）` |
| 密度来源 | `density_source`（`lib.rs:638`，枚举 `AssumedDefault`/`Assigned`） | `AssumedDefault` → **StatusPill degraded 文案逐字「假设默认 7850（未指定材料）」**（detail=`density_source=AssumedDefault`）；`Assigned` → live「已指定材料密度」 | 缺失 → `不可用（内核未返回密度来源）` |
| 惯量张量 | `inertia_world_origin_kg_m2`（`lib.rs:620`） | 3×3，`toExponential(3)`，单位 kg·m²，表格有 sr-only caption | **null → `不可用（原因）`**：原因优先级 `inertia_unavailable_reason`（独立契约名）→ `mass_property_note`（快照名，即 `INERTIA_UNAVAILABLE_REASON`）→ 通用「该快照未携带惯量张量（null 表示未知，不是零）」；**绝不填全 0 矩阵** |
| 惯量分量 | `inertia_components_kg_m2`（`lib.rs:627`） | reader 已读取并保留（当前不单独显示，张量已覆盖） | 缺失 → null（不影响张量显示） |
| 质量精度 | `mass_property_accuracy`（`lib.rs:630`） | `BrepIntegration` → live「B-Rep 边界积分（二阶矩来自真实几何）」；`AnalyticVolumeOnly` → degraded「解析体积（该后端无二阶矩积分器，惯量不可用）」 | 缺失 → unknown「未提供质量精度声明」（灰，绝不绿） |
| 数据来源 | `steps[activeStepIndex]` + `step_index/feature_name` | 「步骤 i/n · feature 的快照（只读）」 | 快照缺失 → 整块 Skeleton + role=status「评估中…」 |
| （说明） | `hasNoMassChannel` | 无 WP-D1 通道时整块追加「该快照没有 WP-D1 质量通道…体积/面积/质心来自基础字段」 | 离线 mock 场景即走此分支（见 §⑧） |

**后端证据**：两后端在快照里**总是**填质量通道（无材料时用 7850 + `AssumedDefault`）：`crates/aether-kernel/src/tessellator.rs:1477-1505`（analytic，`inertia=None`）、`crates/aether-kernel-occt/src/mesh.rs:231-261`（OCCT，真 B-Rep 二阶矩）；常量见 `crates/aether-contracts/src/lib.rs:260-274`。

### 2.4 参数（`types/contracts.ts:26` `UiParameterContract`）

| UI 元素 | 契约字段 | 说明 / 未知处理 |
|---|---|---|
| 分组 | `group` | 原始顺序 + 可折叠 accordion；**不伪造分组**（空 group 原样保留） |
| 标签 | `label` | 空则显示 `name`（不合成中文名） |
| 参数名 | `name` | mono |
| 当前值 | `value` + `unit` | `NumberInput` + 单位后缀；2 位小数（`NumberFormatSpec`） |
| 滑杆范围 | `min`/`max` | **仅「滑杆范围」，tooltip/行内文案明写非规格边界**（05 §6.2 H10 / S08：契约没有 `min_declared/max_declared`） |
| 步进 | `step` | NumberInput 的 ↑↓/Shift×10/Alt×0.1 与滑杆 step |
| 公差 | `tolerance_upper`/`tolerance_lower` | 对称 → `±0.02`；非对称 → `+0.02 / −0.01`；单边 → `+0.02 / −0`、`+0 / −0.01`；**都没有 → 不渲染公差徽标**（不显示 "±0"） |
| 可变性 | `mutability_kind` | 三态徽标（§③）；未知枚举 → 「未知可变性」+ 按只读处理 |
| 源码定位 | `literal_span` | 本 WP 不改源码跳转（G4 编辑器联动负责）；行内说明文案提及其语义（不新增假交互） |

---

## ③ 参数行状态机

```
                    ┌─────────────────────────── mutability_kind ───────────────────────────┐
                    │ DirectLiteral        →  可编辑（字面量）                               │
                    │ SingleParamRef       →  可编辑（谨慎；契约当前把多数参数都标成它，N4）  │
                    │ CompoundExpression   →  只读：NumberInput readOnly、无滑杆，徽标解释   │
                    └───────────────────────────────────────────────────────────────────────┘
                                              │
              NumberInput 提交（Enter/blur/↑↓/±/scrub）        Slider 拖动（onChange）
                          │                                        │
              ┌───────────▼─────────────┐                  ┌───────▼─────────┐
              │ raw 文本先校验           │                  │ draft 仅本地显示 │
              │ 非数字 → 原语就地错误    │                  │ dirty=true       │
              │ 越界 → 行内红字，不提交  │                  │ ≥120ms 无新事件  │
              └───────────┬─────────────┘                  │ 或 pointerup/    │
                          │ 合法且 ≠ 当前值                   │ keyup → flush    │
                          ▼                                  └───────┬─────────┘
                 updateParameterValue(name, value)  ◄──────────────┘（一次事务）
                          │  （mock: 本地重算；live: 写 span + POST /api/evaluate）
                          ▼
                 pendingBackendSync = true
                          │
        ┌─────────────────┴──────────────────┐
        ▼                                    ▼
  成功 pending=false                  失败 lastError=… / pending=false
  行内「重建中…」消失                 面板 ErrorState（role=alert，原文 lastError）+ [重试]
```

覆盖状态：**可编辑 / 引用（谨慎）/ 表达式只读 / 拖拽中（draft dirty，视觉即时、模型未动）/ 越界（行内错误、未提交）/ 非法输入（原语 `error.invalidNumber`、未提交）/ 重建中（Spinner+role=status）/ 失败（ErrorState+重试）**。

其他细节：
- **不提交相同值**：提交值与 store 当前值差 <1e-9 直接丢弃（避免无意义重建）。
- **越界不 clamp 成边界**：`NumberInput` 原语会静默 clamp，所以 G5 在捕获阶段读取用户原始文本，越界时报错且**不调用 store**（原语仍 clamp 显示，但面板把行标红并提示"未提交"）。
- **debounce 常量**：`PARAM_SLIDER_DEBOUNCE_MS = 120`（导出，可在测试/集成中引用）。
- **滑杆范围校验**：draft 先 clamp 到标的 `[min,max]`（滑杆本身也不能越界）；手输越界走错误分支。

---

## ④ `param-control-*` testid 与旧测试迁移

### 4.1 新契约（已导出）

```ts
// features/params/index.ts（也 re-export 自 ParamRow.tsx）
paramControlTestId(name: string): string  // → `param-control-${name}`
paramPendingTestId(name: string): string  // → `param-pending-${name}`（行内重建中指示）
```

DOM 落点：
- `param-control-<name>`：**整行容器** `<div role="group" aria-labelledby=… data-param-name data-mutability>`，
- 行内数字框：`role="spinbutton"`（`NumberInput`，`id="param-control-<name>-input"`），
- 行内滑杆：`role="slider"`（在 `data-testid="param-control-<name>-slider"` 容器里），
- 行内重建指示：`data-testid="param-pending-<name>"`，`role="status"`。

### 4.2 旧测试 `param-slider-*` 的迁移方式

旧面板 `AutoParamPanel` 的 `param-slider-<name>` 是**滑杆 input 自己**，新面板不再把行绑在滑杆上（一行 = 数值框 + 滑杆 + 公差 + 徽标），因此迁移为：

| 旧断言（`workbench.test.ts:797-836` 的 AutoParamPanel describe） | 新断言（若测试切到 `ParamsPanel`） |
|---|---|
| `getByTestId("param-slider-body_length")` | `within(getByTestId(paramControlTestId("body_length"))).getByRole("slider")` |
| `fireEvent.change(sliderInput, {target:{value:"150"}})` 后立即断言 store | `getByRole("spinbutton")` + `fireEvent.change` + `fireEvent.blur`（**同步提交**）；或滑杆改值后 `vi.advanceTimersByTime(PARAM_SLIDER_DEBOUNCE_MS)`（debounce） |
| 断言 `120.00 mm` 文本 | spinbutton `.value === "120.00"` + 行内单位后缀 `mm`（`NumberFormatSpec` 2 位） |

> **旧测试文件一个字都没改**：`AutoParamPanel` 与其 2 条测试仍绿（全 30 条新测试之外）。Lead 集成替换后，按上表迁移那 2 条即可（plan §6 已登记"有意识改写"）。

---

## ⑤ 可访问性（a11y）清单

| 类别 | 实现 |
|---|---|
| 面板语义 | 默认模式用 G0 `Panel`（`section[aria-labelledby]` + 唯一 `h2`）；`embedded` 模式由 G1 dock 的 `Panel` 提供 h2 |
| 分区 | `InspectorSection` = `section[aria-labelledby]` + `<h3>`（选择摘要/几何属性/特征来源/质量属性），标题级差 2→3 |
| 参数行 | `role="group"` + `aria-labelledby`（label 独立可读）；行容器 `data-param-name`/`data-mutability` |
| 数值输入 | `role="spinbutton"`、`aria-valuenow/min/max`、`aria-valuetext`（"120.00 mm"）、`inputMode=decimal`、`aria-invalid`+`role=alert` 错误 |
| 滑杆 | 原生 `input[type=range]` → `role=slider`、`aria-valuenow/min/max`、`aria-valuetext`；键盘 ←→/Home/End/PageUp/Down；键盘抬起立即 flush |
| Tab 顺序 | 自然 DOM：数值框 → 滑杆 → 可变性徽标按钮 → 范围说明按钮；分组头可聚焦；不设正 tabIndex |
| 键盘步进 | 原语支持 ↑↓（Shift×10 / Alt×0.1）、Enter 提交、Esc 还原；测试覆盖 ArrowUp |
| 状态播报 | 重建中：`role=status aria-live=polite`；错误：`role=alert`；徽标解释 `role=note` + `aria-expanded/aria-controls` |
| 三重编码 | 四态 `StatusPill`（色+形+文本）；滑杆范围提示同时有可见文字与 tooltip；颜色从不是唯一通道 |
| 名称 | 所有按钮有可见文字或 `aria-label`；`IconButton.label` 由 G0 类型强制；多选行 `aria-pressed` + 完整 `aria-label`（面 F12，圆柱面，面积…，点击高亮） |
| 表格 | 惯量张量 `<table>` + `<caption class=sr-only>`（单位 kg·m²） |
| 焦点 | 沿用 G0 base 层 `:focus-visible` 焦点环；`prefers-reduced-motion` 由 G0 全局处理 |
| 语言 | 行内 zh/en 对 + `useLocale` 订阅，切换语言即重渲染（`<html lang>` 由 G0 i18n 维护） |

---

## ⑥ 测试清单（新增 30 条，jsdom，`@testing-library/react`）

### 6.1 `src/features/params/ParamsPanel.test.tsx`（13 条）

| # | 用例 | 断言要点 |
|---|---|---|
| 1 | renders contract groups with formatted values, slider ranges and PMI tolerances | 分组头、`param-control-*`、spinbutton 值 `120.00`、`滑杆范围 60.00 mm – 250.00 mm`、`±0.021` |
| 2 | collapses and expands a contract group | `aria-expanded` + 行显隐 |
| 3 | filters by label/name/group + empty state | `bore` 命中、`zzz` → 「无匹配参数」、清空恢复 |
| 4 | formats asymmetric tolerances and omits absent ones | `+0.02 / −0.01`、`±0.02`、无公差行不含 `±0` |
| 5 | renders the three mutability states and explains them on click | 三徽标文案、`readOnly` 差异、表达式无滑杆、点击 → `role=note` |
| 6 | commits numeric edits through the injected store seam | `onCommitParameter("body_length", 150)` 一次 |
| 7 | writes the edited literal back into the source through the real store | store 参数 = 150 且源码含 `120.000mm → 150.000mm` 重写 |
| 8 | rejects out-of-range typed value inline instead of committing clamped | 行内「超出参数契约范围」、未调用 commit、`aria-invalid=true` |
| 9 | debounces slider drags and commits one transaction | 3 次拖动 → 119 ms 未提交 → 120 ms 提交一次 = 150 |
| 10 | shows inline rebuilding state while pendingBackendSync | `params-pending` + `param-pending-*` 文本「重建中」 |
| 11 | surfaces lastError with raw reason and retry | `role=alert` 含原文 + 重试回调 |
| 12 | steps the value with the keyboard and commits once | ArrowUp → 120.5 |
| 13 | exposes spinbutton/slider a11y bounds + pending design-table | `aria-valuemin/max/now`、`aria-valuetext`、`非规格边界` 文案、设计表 disabled+title=G6 |

### 6.2 `src/features/inspector/InspectorPanel.test.tsx`（17 条）

| # | 用例 | 断言要点 |
|---|---|---|
| 1 | renders the full face metadata grid | 面 F12、圆柱面、412.70 mm²、质心/法向/bbox/来源/内腔/半径 12.00 mm |
| 2 | shows 不可用（原因） for zero/absent fields | 零法向、缺半径、面积 NaN → 专门文案；无 `0.00 mm²` |
| 3 | unknown surface kind stays raw | `未知表面类型（WeirdSurface）` |
| 4 | multi-face aggregate + row highlight seam | `2 个面`、`650.50 mm²`、`平面 ×1`/`圆柱面 ×1`、点击行 → store `selectedFaceIds=[7]` |
| 5 | stale selection ids reported missing | 「面 F99」「不可用」+ summary 提示 |
| 6 | edge metadata | E5、120.00 mm、中点/切向/90.00°/凹边/F2·F5；来源区明说边契约无 provenance |
| 7 | empty state |「未选择对象」+ 引导文案 |
| 8 | no snapshot note + mass skeleton | `snapshot-unavailable`、`mass-properties-skeleton`、「评估中」 |
| 9 | pending rebuild hint | `inspector-content` 含「重建中」 |
| 10 | provenance step + degraded warning | 圆角、`L24–24`、`-240.00 mm³`、「已降级」、原因、`data-status=degraded` |
| 11 | orphan provenance name | 「不可用（当前时间线中没有与该来源同名的特征步）」 |
| 12 | mass AssumedDefault | mm³+cm³ 双单位、3.7680 kg、7850 kg/m³、**「假设默认 7850（未指定材料）」**、B-Rep 精度、惯量 `1.600e-2` |
| 13 | inertia=null | 「不可用（原因）」+ 后端原文、无 0 矩阵、精度 pill=degraded |
| 14 | missing mass channel | 质量/密度「不可用」、WP-D1 通道缺失说明 |
| 15 | 真实 mock provider 端到端 | 步骤 2 的圆柱面（F7，R12，内腔，`main_servo_bore`）正常渲染；质量块明说「该快照没有 WP-D1 质量通道」且质量 `不可用`（不伪造 7850） |
| 16 | params tab via `paramsSlot` | tab 切换、`hidden` 属性翻转 |
| 17 | a11y sections | ≥3 个 h3、mass 区 role=status、selection-summary 存在 |

合计 **30 条**（要求 ≥12），全部通过；旧 125 条基线测试未改（全树当前 344/349，5 条红均为并行 WP-G3/G4/G6 新测试，见 §⑦）。

---

## ⑦ 实测命令与输出

环境（plan §8）：

```bash
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"
cd /g/newcad
```

### 7.1 类型

```bash
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
# → EXIT=2，3 个 error，全部在并行 WP 文件（commands/host.ts、commands/registry.ts 缺
#   catalog、features/viewport/__tests__ 缺 store/viewportStore），**G5 路径 0 条**
grep -E "features/(params|inspector)|lib/(paramFormat|measureFormat|uiText)" tsc.log
# → NO ERRORS IN WP-G5 FILES
# 更严：--noUnusedLocals --noUnusedParameters 同样 G5 0 条
```

证据：`logs/tsc-full.log`、`logs/tsc-g5-filtered.log`。

> ⚠ 全树 tsc 红的原因不是本 WP：本 WP 开始时（23:13）全树 tsc 已因 G3 `ViewportEngine` 等报错；G5 期间 G1/G6 文件继续出现/推进。**Lead 集成后必须重跑全树 tsc**（预期 0 错）。

### 7.2 单测（G5 自带）

```bash
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/params src/features/inspector
# → Test Files  2 passed (2)
#    Tests      30 passed (30)
```

证据：`logs/vitest-g5.log`。

### 7.3 全量单测（当前快照）

```bash
node "$PNPM" --dir apps/workbench-ui exec vitest run
# → Test Files  4 failed | 38 passed (42)
#    Tests      5 failed | 344 passed (349)
# 5 条失败全部属并行 WP：api/endpoints（G6 import 字节体）、
# features/capabilities ×2（G6）、timeline/probe（G4 rAF 假定时器）、
# viewport/__tests__/ViewCube（G3 键盘激活）。G5 的 30 条全绿（见 7.2）；
# G5 未改任何他人测试。
```

证据：`logs/vitest-full.log`。

### 7.4 写域 / 红线核查

```bash
git diff --name-only -- \
  apps/workbench-ui/src/store/cadStore.ts \
  apps/workbench-ui/src/types/contracts.ts \
  apps/workbench-ui/src/lib/format.ts \
  apps/workbench-ui/src/lib/params.ts \
  apps/workbench-ui/src/components/AutoParamPanel.tsx \
  apps/workbench-ui/src/api apps/workbench-ui/package.json
# → （空）
```

> `App.tsx` 当前在 `git diff` 里显示为已修改，那是并行 WP-G1/G7 的集成接线（G5 从未写入 App.tsx；G5 的全部产出是 §1.3 的未 tracked 新文件 + 本 REPORT/logs）。`layout/**`、`commands/**`、`src/i18n/**`、其他 feature 目录同理未由 G5 触碰。

- 未改 `cadStore.ts`、`types/contracts.ts`、`lib/{params,format}.ts`、`api/**`、`App.tsx`、`layout/**`、`commands/**`、G0 文件、其他 feature 目录；
- 未删/未改旧 `AutoParamPanel.tsx` 及其旧测试；
- 未新增 npm 依赖（`package.json`/lockfile 无 diff）；
- 未跑 cargo、未改 `dist/`、未动完整性清单；
- 未发起任何网络请求（组件只读 zustand store 与契约；重试按钮只调 store action）。

---

## ⑧ 未覆盖 / 显式 pending（诚实边界）

| # | 项 | 现状 | 原因 / 后续 |
|---|---|---|---|
| 1 | **设计表入口** | 按钮 disabled，title/aria「设计表：G6 设计表接线后可用」 | 设计表 MCP/HTTP 通道属 WP-G6（`aether_export_design_table` 等）；本 WP 不伪造入口 |
| 2 | **重置（恢复源码初值）** | 按钮 disabled，原因「源码初值不可得（会误改源码）」 | `UiParameterContract` 无 initial/default 字段；用当前值或猜值回写都是撒谎。需要后端补 `initial_value` 或前端历史层（G7）后再启用 |
| 3 | **多选高亮与视口联动** | 面行点击调 `toggleSelectedFaceId`（store 唯一选择 API）；边行点击写本地 `useInspectorSelectionStore` | G3 的 Picker/viewportStore 正在并行开发；边选择契约形状已按未来 store 设计（`selectedEdgeIds`/`toggleSelectedEdge`），G3/G7 接线或迁移即可 |
| 4 | **点选后"跳转/缩放"** | 仅高亮（接口限制），无相机 fly-to / 无代码行跳转 | 任务书「暂只做高亮接口调用」；相机/编辑器联动分别属 G3/G4 |
| 5 | **材料/密度编辑** | 只读展示 `density_source`；不提供材质输入 | `/api/evaluate` 不接受 `density_kg_m3`（05 §6.4 N5），MCP 路径属 G6；G5 只诚实展示假设值 |
| 6 | **离线 mock 的质量数值** | 离线 demo 显示「该快照没有 WP-D1 质量通道」+ 不可用原因 | mock provider（`providers/aerospaceValveMockProvider.ts`）不在 G5 写域，其 `buildMockSnapshots` 未生成质量字段；live `/api/evaluate` 两后端都会填（`tessellator.rs:1502`、`mesh.rs:258`）。**不用 UI 推导质量冒充后端** |
| 7 | **多体聚合/表示诚实性（H12）** | 质量块只按快照字段展示，未额外消费 `representation_honesty` | H12/H14 的全局徽标归 G6「诚实性接线」；G5 不重复造状态 |
| 8 | **参数列表虚拟化** | 直接渲染（分组内参数规模小） | 契约参数通常 <100；超大程序可后续换 `VirtualList` |
| 9 | **单位全局切换** | 只读展示当前单位 | 全局显示单位属 shell（G1/G7）；面板内自造第二单位态会与状态栏分叉 |
| 10 | **i18n 词条入典** | 面板文案为 zh/en 内联对（经 `useLocale` 响应切换） | 任务禁止改 G0 文件（`src/i18n/**`）；G7 收口时可按 `lib/uiText.ts` 的对子逐条提升为 `zh-CN.ts/en.ts` key（一对一，无逻辑改动） |
| 11 | **`param-slider-*` 旧 testid** | 新面板不发射该 testid（语义已从"滑杆行"变为"整行"） | 迁移表见 §④；旧面板与其测试未动，Lead 替换时按表迁移 2 条测试 |
| 12 | **后端 N4（mutability 分类）** | 当前所有参数都报 `SingleParamRef` | UI 已按三态实现；`SingleParamRef` 按 03 §5.3 允许「谨慎编辑」。后端修 `to_ui_parameters` 后自动获得真三态（无 UI 改动） |

---

## ⑨ 集成说明（导出名 / 挂载位置 / 需要的 context）

### 9.1 导出名（稳定接口）

```ts
import { InspectorPanel, MassProperties, FaceDetails, EdgeDetails, SelectionSummary,
         useInspectorSelectionStore } from "../features/inspector";
import { ParamsPanel, paramControlTestId, paramPendingTestId,
         PARAM_SLIDER_DEBOUNCE_MS } from "../features/params";
```

`InspectorPanel` props：`paramsSlot?（ReactNode，作为"参数"tab）`、`title?`、`defaultTab?("inspect"|"params")`、`embedded?`、`className?`。
`ParamsPanel` props：`title?`、`embedded?`、`onCommitParameter?(name,value)`（事务覆盖 seam，默认 `cadStore.updateParameterValue`）、`onRetrySync?`（默认 `syncWithBackend`）、`initialQuery?`、`className?`。

### 9.2 挂载位置（G1 `panelApi.registerPanel` 契约，`layout/panelApi.ts`）

G1 的 `PanelSlotHost` 规定：**dock 已提供唯一标题行；注册的 feature 面板裸渲染**。因此注册时必须传 `embedded`：

```tsx
import { registerPanel } from "../layout/panelApi";
import { InspectorPanel, ParamsPanel } from "../features/...";

// 右侧 dock：属性检查器（内含"属性 / 参数"两个页签，符合 IA 草图）
function InspectorDockPanel() {
  return <InspectorPanel embedded paramsSlot={<ParamsPanel embedded />} />;
}
registerPanel("right", {
  id: "inspector.properties",
  titleKey: "inspect.inspector",
  icon: "SlidersHorizontal",
  order: 10,
  component: InspectorDockPanel,
});

// （可选）左侧 dock 独立参数页：替换 AutoParamPanel 的第二 tab
function ParamsDockPanel() {
  return <ParamsPanel embedded />;
}
registerPanel("left", {
  id: "params.list",
  titleKey: "inspect.parameters",
  icon: "SlidersHorizontal",
  order: 20,
  component: ParamsDockPanel,
});
```

- 单独使用（不经 dock）：直接 `<InspectorPanel/>` / `<ParamsPanel/>`，它们自带 G0 `Panel` 标题行。
- **不要**在 G1 dock 里再包一层 Panel（会出现双标题行，违反 03 §1.5）。
- 边选择接线（G3/G7）：Picker 拾取到边时调用
  `useInspectorSelectionStore.getState().toggleSelectedEdge(edgeId)`；
  若 G3 的 `viewportStore` 增加 `selectedEdgeIds`，把 `store/selectionStore.ts` 删掉、把 `InspectorPanel` 的两行 selector 换过去即可（形状一致）。

### 9.3 需要的 context / provider

- **无必需 Provider**：组件只依赖 zustand store、G0 `i18n`（模块级，自动 `initI18n` 由 `AppProviders` 做）与 CSS token（`<html data-theme>`）。不调用 `useTheme()`，因此在裸 jsdom / 任意 shell 中均可渲染。
- 主题/密度：行高用 `min-h-row`（`--row-regular` token）；密度切换由 G1 `uiStore` 改 CSS 变量即可生效，无需改 G5 代码。
- 需要 `AppProviders`（或等价）保证 `initI18n()` 已跑、`data-theme` 已设，视觉才正确；逻辑不依赖。
- 历史/撤销（G7）：传 `onCommitParameter` 把提交包进文本事务；`onRetrySync` 可指向统一的"重试求值"命令。

### 9.4 与并行 WP 的接口面

| 对方 | 接口 | 状态 |
|---|---|---|
| G0 | `components/primitives`（Panel/NumberInput/SliderField/Tabs/Badge/StatusPill/EmptyState/Skeleton/Spinner/ErrorState/Tooltip/IconButton/Button/Table 未用/`formatNumber`/`resolveNumberFormatSpec`）、`design/contracts.NumberFormatSpec`、`i18n.{t,useT}` | 只 import，未改 |
| G1 | `layout/panelApi.registerPanel`、`PanelSlotHost`（embedded 约定） | 已按冻结契约写集成片段，未改 G1 文件 |
| G3 | `SelectedEdge` 本地通道（临时）；G1 dock/`panelApi` | 待接线（见 §⑧-3） |
| G4 | 无直接依赖；`literal_span` 跳转留给编辑器联动 | 文档说明 |
| G6 | 设计表（pending 文案已指 G6）；质量 H12 徽标 | 纹理独立 |
| G7 | i18n 词条提升（`lib/uiText.ts` 对子）；`onCommitParameter` 历史路由；整体挂载 | 见 §⑨ |

---

## 10. 附：关键实现决策与理由（供审查）

1. **为什么有 `embedded`**：G1 `PanelSlotHost`/`SideDock` 已用 G0 `Panel` 提供 dock 唯一标题行（03 §1.5 禁止嵌套标题）；面板必须能裸渲染。默认非 embedded 便于独立使用/截图/测试。
2. **为什么 `SingleParamRef` 可编辑**：03 §5.3 明确该态是「输入框 + ≡ 徽标，⚠ 谨慎」，只有 `CompoundExpression` 只读；且后端当前把全部参数硬编码为 `SingleParamRef`（N4），若按字面只读，真实产品里参数面板将完全不可编辑——那不是诚实，是功能缺失。徽标 + 解释文案把"你在改什么"讲清楚。
3. **为什么不用 `lib/format.formatNumber`（Intl）而用 primitives 的 `formatNumber`**：任务要求"数值统一走 `NumberFormatSpec`"，`components/primitives/format.ts` 是 G0 冻结的格式化入口；代价是千位分隔符（Intl grouping）不可得 → 显示 `480000.00 mm³`。若要分组，应在 G0 冻结入口扩展（G7 决策），不在 G5 私开第二套格式化。
4. **为什么越界校验在捕获阶段读原始文本**：`NumberInput` 按设计 clamp 到 `[min,max]`，直接用它会把 999 静默变成 250 并提交——正是任务要禁止的"越界当合法"。捕获阶段读取用户原文 → 越界报错且**不触碰 store**。
5. **为什么质量字段用防御性 reader**：`types/contracts.ts` 是只读现有资产且未声明 WP-D1 字段；Rust 契约确实会序列化这些键（snake_case）。reader 只读真实键、`null` 即未知；将来 TS 契约补齐后可直接替换为类型字段（字段名/单位已在 §② 对齐 Rust）。
6. **为什么不显示"0 个相邻面 / 0 个来源"**：空数组在这些契约里语义是"内核没返回"，显示 0 会把"未知"伪装成"确定没有"（C12/§6.2）。统一 `不可用（原因）`。
