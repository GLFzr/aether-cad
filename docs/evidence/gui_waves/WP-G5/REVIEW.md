# WP-G5 · 独立审查报告（属性检查器 / 参数面板 / 质量属性）

| 项 | 值 |
|---|---|
| 审查者 | 独立审查（rev-g5，无记忆复核：只信代码与实测，不采信 REPORT 的结论） |
| 对象 | `apps/workbench-ui/src/features/inspector/**`、`features/params/**`、`src/lib/{paramFormat,measureFormat,uiText}.ts`；交付报告 `docs/evidence/gui_waves/WP-G5/REPORT.md` |
| 要求来源 | `docs/GUI_OVERHAUL_PLAN.md` §5/§7（G-7 诚实性、G-1 测试）；`docs/evidence/gui_research/03_industrial_cad_ux_patterns.md` §5（三段式 / 参数行 / mutability 三态 / §5.4 失败回滚）；`docs/evidence/gui_research/05_kernel_capability_matrix.md` §6.2 H10/H11、§6.3；G0 契约 `types/contracts.ts`、`design/contracts.ts NumberFormatSpec` + primitives |
| 基线 | `master@cb37530`（G0 已提交），未 commit 的工作树；审查期间工作树仍在被并行 WP 修改（见 §2.4） |
| 路径约定 | 下文 `src/...` 均指 `apps/workbench-ui/src/...` |

---

## ① 判定

> ### **有条件通过（Conditional Pass）**
>
> **无 P0**。核心要求成立：G5 30/30 测试真实通过；质量/惯量/密度边界没有把"未知"伪造为数字；参数编辑确实一次事务、越界不提交；数据源逐字段可回溯到 Rust 契约。
>
> **但存在 2 个 P1、10 个 P2**，其中 P1 是"UI 关于自身行为的陈述与实现相反"（诚实性直接相关），必须在 G7 集成/验收前修掉；P2 中另有 7 条是 REPORT 对代码的具体断言不成立（报告准确性）。

| # | 维度 | 结论 |
|---|---|---|
| 1 | 诚实性（重点） | **有条件通过**：逐边界核对 15 条，11 条通过、4 条不通过（P1-1/P1-2/P2-1/P2-3） |
| 2 | 参数编辑正确性 | **有条件通过**：提交次数/防抖/越界/三态/重建中/错误均实测正确；未知枚举只读语义自相矛盾、live 失败无回滚、`lastError` 归因过宽 |
| 3 | 数据来源 | **通过**：WP-D1 键逐一与 Rust 契约核对一致，`/api/evaluate` 不裁剪未知字段；唯一"永不出现的键"有 `??` 兜底且报告已注明其独立契约来源 |
| 4 | a11y | **有条件通过**：抽查 8 处 + Tabs 均成立；`disabled` 按钮的禁用原因对键盘/读屏不可达（P2-8） |
| 5 | 外壳/后续集成 | **有条件通过**：组件自包含、无 Provider；`registerPanel` 片段缺必填 `title`（P2-6）；边选择双源未接线（P2-10）；G7 事务 seam 可用 |
| 6 | 纪律 | **通过**：零新依赖、零外链、零硬编码 hex、未改冻结文件、未删旧组件、dist/package/lock 零改动、写域全部在允许范围 |
| 7 | 报告准确性 | **有条件通过**：27 文件/4,359 行/30 测试名/字段来源表/自带日志全部可复现一致；但有 7 处具体断言与代码不符（P2-7） |

---

## ② 实测摘要

### 2.1 本次审查实跑（自己跑，不引用 REPORT 日志）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit
node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/params src/features/inspector
node "$PNPM" --dir apps/workbench-ui exec vitest run
```

| 时刻 | 命令 | 结果 | G5 责任 |
|---|---|---|---|
| 23:39 | `tsc --noEmit` | **4 错**：`src/commands/CommandLayer.tsx:50`、`src/commands/icons.ts:14,23`（均 `src/commands/**` = G2 写域） | **0 条** —— G5 路径全清 |
| 23:55 | `tsc --noEmit` | **1 错**：`src/commands/catalog.ts:169`（G2） | **0 条** |
| 23:39 | `vitest run src/features/params src/features/inspector` | **2 files / 30 tests passed** | 全绿 |
| 23:53 | 同上（工作树已被并行 WP 改过之后复跑） | **2 files / 30 tests passed** | 全绿（对并行改动稳健） |
| 23:39 | 全树 `vitest run` | 49 files，397 passed / **1 failed**（`src/features/timeline/probe.test.ts`，G4 rAF 假定时器） | 0 条红 |
| 23:55 | 全树 `vitest run` | **61 files / 510 tests 全部通过** | 0 条红 |

> 结论：**"全树红"全部属于并行 WP，且随其收敛在缩小；G5 从未贡献红点。** 全树 red 拆分记录如上，符合任务"分开记录"要求。

### 2.2 与 REPORT 自带日志对照（`docs/evidence/gui_waves/WP-G5/logs/`）

| 报告声明 | 日志实测 | 结论 |
|---|---|---|
| G5 30/30 | `vitest-g5.log`：2 passed / 30 passed，EXIT=0 | ✅ 一致 |
| 全树 tsc 3 错（commands/host、commands/registry、viewport 测试），G5 0 条 | `tsc-full.log`：EXIT=2 / ERROR_COUNT=3，错误文件与报告一致 | ✅ 与当时快照一致（现已被并行 WP 推进） |
| 全树 344/349，5 红属 G3/G4/G6 | `vitest-full.log`：4 failed files / 344 passed / 5 failed | ✅ 与当时快照一致（现已被并行 WP 推进为 510/510） |
| 更严 `--noUnusedLocals --noUnusedParameters` 下 G5 0 条 | `tsc-g5-filtered.log` 有记录 | ✅（报告之外的加分证据） |

### 2.3 规模 / 文件 / 测试清单核对（逐项实测）

- 交付 **27 个文件 / 4,359 行** = 源码 3,561 + 测试 586 + fixtures 212：`wc -l` 实测 **4,359**，逐文件行数与 REPORT §1.3 表格**全部一致**，无一虚报。
- 测试：`grep -c "it("` = ParamsPanel 13 + InspectorPanel 17 = **30**（要求 ≥12）；无 `.skip/.todo`；测试名与 REPORT §6.1/§6.2 的 30 行清单**逐字对应**。
- 测试依赖只用既有 `vitest / @testing-library/react / zustand / lucide-react`，**0 新依赖**。

### 2.4 纪律核对（逐条实测）

| 项 | 证据 | 结论 |
|---|---|---|
| 零新依赖 | `git diff -- apps/workbench-ui/package.json package.json pnpm-lock.yaml` → 空 | ✅ |
| 零外链 / 零网络 | G5 目录 `grep -E "https?://\|fetch\(|axios|XMLHttpRequest"` → 0 | ✅ |
| 零硬编码 hex | G5 目录 `grep -E "#[0-9a-fA-F]{3,8}"` → 0（全部用 token class） | ✅ |
| 未改冻结文件 | `git status` 中 `src/store/cadStore.ts`、`src/types/contracts.ts`、`src/lib/format.ts`、`src/lib/params.ts`、`src/api/**`、`components/AutoParamPanel.tsx` 均未出现在修改列表 | ✅ |
| 未删旧组件 | `components/AutoParamPanel.tsx` 无 diff；`workbench.test.ts` 无 diff，其 2 条旧测试仍绿（全树 510 通过中） | ✅ |
| dist 零改动 | `git ls-files apps/workbench-ui/dist` = 3 个受控文件，`git status -- dist` 空 | ✅ |
| 白名单 | 交付文件 = REPORT §1.3 的 27 个：`features/{inspector,params}/**` + `src/lib/{paramFormat,measureFormat,uiText}.ts` + `docs/evidence/gui_waves/WP-G5/**` | ✅ |
| 未改 App/外壳/其他 feature | G5 源码 import 清单实测：仅 `react / zustand / lucide-react / components/primitives / types/contracts / store/cadStore / i18n / lib/*`，**无 `layout/**`、`commands/**`、其他 feature** | ✅ |

> ⚠ 工作树是共享的且在审查期间持续变化：23:38 有 6 个 tracked 文件被改，23:50 变为 18 个（`design/contracts.ts`、`StatusPill.tsx`、`i18n/*`、`primitives/{Dialog,Popover,Table,NumberInput}*`、`styles/*`、`tailwind.config.js`）。逐 diff 核对：这些改动内容是 **G0 六态 `StatusKind` 补丁（C12：library-only/absent）+ primitives 修复**，与 G5 需求无因果关系；G5 只 import 未改。**G5 报告"未改 G0 文件"的声明成立。** 但其中 `NumberInput.tsx` 的行为补丁（`emit()` 去重）在审查期间落地——见 §⑤-4。

---

## ③ 七维度结论与证据

### 3.1 诚实性（重点）：有条件通过

逐条核对任务点名的边界（每条都落到代码行，且尽量有测试反证）：

| # | 边界条件 | 代码路径 | 实测行为 | 判定 |
|---|---|---|---|---|
| 1 | `density_source = AssumedDefault` | `src/features/inspector/MassProperties.tsx:125,191-216`；`labels.ts:77-80` | 渲染 **degraded** 药丸，文案逐字「假设默认 7850（未指定材料）」，detail=`density_source=AssumedDefault`，另附橙色长句说明"属估算而非材料实测" | ✅ |
| 2 | `inertia = null` | `MassProperties.tsx:118-123,252-256`；`snapshotExtras.ts:119-121` | 只用后端理由（`inertia_unavailable_reason → mass_property_note → 通用文案`），**无 0 矩阵**；测试 `InspectorPanel.test.tsx:287-299` 断言含 "no second-moment integrator" 且 `not.toContain("0.000e+0")` | ✅（格式见 P3） |
| 3 | 缺快照 | `selectors.ts:29-40`；`InspectorPanel.tsx:166-177`；`MassProperties.tsx:74-90` | 质量块整块 Skeleton + `role=status`「评估中…」，且几何区明写"不可用（活动步骤快照尚未返回…）"；不显示任何旧体积/质量 | ✅ |
| 4 | stale id（已选但快照没有） | `selectors.ts:50-64`；`FaceDetails.tsx:221-232`；`SelectionSummary.tsx:191-201` | 逐 id 报"面 F99：不可用（…模型可能已重建）"+ 汇总橙色提示，不静默丢弃 | ⚠ 基本正确，但见 P2-2（同屏还出现"尚未选择对象。"自相矛盾） |
| 5 | 零法向 | `measureFormat.ts:161-164`；`FaceDetails.tsx:66-75` | 平面/曲面分别给专门理由（"内核未返回有效法向（零向量）"/"该曲面没有单一法向"），绝不打印 0.000 | ✅ |
| 6 | 零切向 | `EdgeDetails.tsx:55-57,83-89` | "不可用（内核未返回有效切向（零向量））" | ✅ |
| 7 | 未知表面类型 / 未知凸性 | `labels.ts:96-106`；`selectors.ts:210-239` | 回退原文：`未知表面类型（WeirdSurface）`，同时保留 raw 枚举 mono 显示 | ✅ |
| 8 | 空 `adjacent_face_ids` | 单选网格 `EdgeDetails.tsx:63-66` → 不可用 ✅；**多选行 `EdgeDetails.tsx:175-180`** → `${len} 个相邻面` | 多选行在空数组时渲染 **"0 个相邻面"** —— 正是 REPORT §2.2/§10.6 明确禁止的"把未知显示为 0" | ❌ **P2-1** |
| 9 | 未知 `density_source` 枚举值 | `MassProperties.tsx:125,193-198`；`snapshotExtras.ts:45`（类型允许 `string`） | `status = assumedDefault ? "degraded" : "live"` → 未知值显示**绿色 live** 药丸，文本却回退成"内核未返回密度来源（X）"；未知不该是 live | ❌ **P2-3** |
| 10 | 缺 `mass_property_accuracy` | `MassProperties.tsx:134-148,258-269` | `unknown` 灰药丸「未提供质量精度声明」 | ✅ |
| 11 | 未知 `mutability_kind` | `lib/paramFormat.ts:134-136`；`MutabilityBadge.tsx:63-69`；`ParamRow.tsx:77,196-197` | 徽标回退文案写"**已按只读处理**"，但 `isParamEditable("任意未知值") === true` → 实际**可编辑**（number input 非 readOnly、有滑杆）。UI 对自身行为的陈述与实现相反 | ❌ **P1-1** |
| 12 | 缺省/不适用 `cylinder_radius_mm` | `FaceDetails.tsx:81-83,129-144` | `kind === "Cylinder" \|\| face.cylinder_radius_mm !== null`；字段为 `undefined`（可选字段被省略）时 `undefined !== null === true` → **给平面面渲染"圆柱半径 不可用（内核未返回圆柱半径）"**。离线 mock 的平面面正好省略该键（`providers/aerospaceValveMockProvider.ts:146-158`），可达 | ❌ **P1-2** |
| 13 | 缺面积/边长的多选聚合 | `selectors.ts:108-165`；`SelectionSummary.tsx:102-109` | 任一成员非有限 → 整体"不可用（部分面面积缺失）"，**不把未知当 0 求和**；测试 `:118-142` 覆盖总量 | ✅ |
| 14 | `mass_property_note` 原样透出 | `MassProperties.tsx:109-123,183,254`；Rust `crates/aether-contracts/src/lib.rs:260-274,742-747`、`crates/aether-kernel/src/tessellator.rs:1505` | 质量缺失 → `不可用（<note 原文>）`；惯量缺失 → `不可用（原因）: <note 原文>`。与 Rust 实测一致（analytic 后端 note 就是 `INERTIA_UNAVAILABLE_REASON`；无密度 export 路径 note 是 `NO_DENSITY_ASSIGNED_REASON`） | ✅（"不可用（原因）:" 字面量偏占位符化，P3） |
| 15 | "任何地方把缺失显示为 0" 总核查 | 全目录 | 除 #8 外未发现第二处：体积/面积/质心/包围盒/惯量/质量/密度/半径/公差/范围全部先判 `Number.isFinite`，失败才落 `不可用（原因）`；后端真实 0（如 `volume=0`）才显示 `0.00`，符合"只显示后端真实零"的政策 | ⚠ 仅 #8 一处例外 |

**结论**：诚实性设计是真实且系统的（不是文案堆砌）：未知/零/缺失的**文案与来源**都能追到后端字段；`mass_property_note` 确实原样透出；`AssumedDefault` 不会被当成实测材料。但 4 条边界被讲错/讲反，其中 2 条是 P1。

### 3.2 参数编辑正确性：有条件通过

| 检查项 | 证据 | 结论 |
|---|---|---|
| 写入口唯一性 | 全 G5 只有一个写操作：`ParamsPanel.tsx:87` `commitParameter = onCommitParameter ?? updateParameterValue` → `ParamRow.tsx:97,140`；`grep` 无其他 store 写 | ✅ |
| 数字输入提交时机 | `NumberInput` 只在 Enter/blur/step/scrub 提交（`primitives/NumberInput.tsx:160-203`），G5 直接接 `onChange`；REPORT §④ 描述一致 | ✅ |
| 拖动 debounce 真正合并为一笔 | `useParamDraft.ts:24`（120ms）、`:107-122`（每次 change 重置 timer）；`ParamRow.tsx:143-147`；测试 `ParamsPanel.test.tsx:149-170`：3 次拖动 → 119ms 0 次 → 120ms **恰好 1 次 = 150** | ✅（实测） |
| 松手/键盘立即 flush | `ParamRow.tsx:211-216`（pointerup、Arrow/Home/End keyup → `draft.commit()`）；**此路径无单测**（仅计时器路径被测） | ⚠ 代码正确、覆盖缺口（P3） |
| 越界不 clamp 成边界 | `ParamRow.tsx:114-141` 在捕获阶段读原始文本，越界 `setRangeError` 且 **return 不调 store**；store 侧还有 `cadStore.ts:315` clamp 兜底；测试 `:135-147` 断言"未调用 commit + aria-invalid=true" | ✅（两个边角见 §⑤-4 / P2-9） |
| 相同值不提交 | `ParamRow.tsx:96,139` `Math.abs(next-value)<=1e-9` 丢弃；`useParamDraft.ts:87` 同 | ✅ |
| `mutability_kind` 三态渲染 | `MutabilityBadge.tsx:33-61`；只读语义 `paramFormat.ts:134-136` + `ParamRow.tsx:196-197,208,237-244`（无滑杆+文案"由表达式派生，无滑杆（只读）"）；测试 `:91-107` 断言三态 + `readOnly` 差异 + 表达式无 slider | ✅ 三态正确；❌ 未知态语义（P1-1） |
| 单边/对称公差 | `paramFormat.ts:83-120`：对称→`±x`，非对称→`+u / −l`，单边→`+u / −0`、`+0 / −l`，无公差→**不渲染**；测试 `:82-89` 覆盖对称/非对称/缺省 | ✅ |
| `pendingBackendSync` 表现 | 面板 `role=status`「重建中…（等待内核确认参数）」（`ParamsPanel.tsx:126-136`）+ 每行 `role=status`「重建中…」（`ParamRow.tsx:273-283`）；测试 `:172-179` | ✅ |
| `lastError` 表现 | `ParamsPanel.tsx:113-124` 原文 `details={lastError}` + 重试；测试 `:181-192` 断言 role=alert 含原文 | ✅ 展示正确；但归因/回滚有问题（P2-5） |
| 旧 `param-slider-*` testid 迁移登记 | REPORT §4.2 给了"旧断言 → 新断言"映射表（容器 `param-control-<name>` + `getByRole("slider")`、spinbutton+blur 同步提交、debounce 需推进计时器）；§⑧-11 再次登记；旧组件与旧测试**未改未删**，仍绿 | ✅ **如实登记**，未销毁既有测试语义（新面板不发射旧 testid，属语义升级而非删除；迁移动作明确交给 Lead） |

补充实测（交互细节）：
- 原生 `NumberInput` 的 `onChange` 语义是"提交"，不是"逐键"；因此 G5 不存在"每键入一次重建一次"的问题。
- 滑杆本身把 draft clamp 到 `[min,max]`（`useParamDraft.ts:110`），手输越界走错误分支——两条路径分工正确。

### 3.3 数据来源：通过

- **WP-D1 质量通道逐键核对（Rust 契约 vs 前端 reader）**：`snapshotExtras.ts:123-132` 读取 `density_kg_m3 / mass_kg / inertia_world_origin_kg_m2 / inertia_components_kg_m2 / mass_property_accuracy / mass_property_note / density_source`，全部命中 `crates/aether-contracts/src/lib.rs:607-645` 的真实字段（含 `#[serde(default)]`，无 rename），枚举序列化即 `"AssumedDefault"/"Assigned"`、`"BrepIntegration"/"AnalyticVolumeOnly"`（`lib.rs:278-299`，无 rename_all），与 `labels.ts:72-93` 一致。**没有猜测字段名导致永远 undefined。**
- **payload 不被裁剪**：`src/api/backendClient.ts:268-284` 的 `evaluate()` 只校验 `snapshots` 是数组，直接透传 `body.snapshots` —— 运行时对象保留 WP-D1 额外键，reader 能读到真实值。**这一点是"防御式 reader 方案成立"的关键，实测成立。**
- **唯一"永不出现的键"**：`inertia_unavailable_reason` 在 `ConstructiveStepSnapshot` 中**不存在**（只存在于独立的 `MassPropertiesContract`，`lib.rs:306-322`），`snapshotExtras.ts:119-120` 的第一优先读取在快照路径上永远是 `undefined`。但 `?? readString(record,"mass_property_note")` 兜底，且 analytic 后端确实把 `INERTIA_UNAVAILABLE_REASON` 写进 `mass_property_note`（`tessellator.rs:1505` + `lib.rs:742-747`），测试 `:287-299` 断言到真实 note 文本 → **无功能影响**；REPORT §2.3 也注明它是"独立契约名"，未把它说成快照字段。属 P3 死分支。
- **契约缺口处理**：TS 镜像 `types/contracts.ts` 尚未声明 WP-D1（也未声明 `representation_honesty`/`tolerances`）——G5 用只读 reader 而不是改冻结契约；`types/contracts.ts` 实测无 diff。`UiParameterContract` 无 `min_declared/max_declared`（Rust 侧只有 `ParamDecl` 有，`crates/aether-lang/src/ast.rs:25-38`，未进 UI 契约），G5 因此把 min/max 一律标"滑杆范围（非规格边界）"，**不冒充规格**——与 H10 要求一致。
- **后端实际填充**：`crates/aether-kernel/src/tessellator.rs:1498-1505`、`-occt/src/mesh.rs:254-266` 在无材料时也写 `7850 + AssumedDefault`；analytic 后端 `inertia=None + AnalyticVolumeOnly + note`。REPORT §2.3 的后端证据**属实**。
- **离线 mock 无质量通道**：mock provider 是手写 TS 快照（`providers/aerospaceValveMockProvider.ts`），不含 WP-D1 键 → `hasNoMassChannel===true` → UI 明说"该快照没有 WP-D1 质量通道"，不伪造 7850；测试 `:314-329` 走真实 mock store 端到端验证。**处理诚实。**
- 契约必填字段缺失（`faces/edges/adjacent_face_ids/normal` 等）在运行时**不在防御范围**：`snapshot?.faces ?? []` 有兜底，但 `edge.adjacent_face_ids.length` 等在字段缺失时会抛错而非降级——契约必填，概率低（P3）。

### 3.4 可访问性：有条件通过（抽查 8 处 + 1 组）

| # | 抽查点 | 代码/测试证据 | 结论 |
|---|---|---|---|
| 1 | spinbutton + `aria-valuemin/max/now/valuetext` | `primitives/NumberInput.tsx:280,289-292`；测试 `ParamsPanel.test.tsx:209-213` 断言 role/min/max/now | ✅ |
| 2 | slider + `aria-valuemin/max/now/valuetext` | `primitives/SliderField.tsx:71-85`；测试 `:215-218` 断言 min/max/valuetext 含单位 | ✅ |
| 3 | 参数行分组语义 | `ParamRow.tsx:155-166`：`role="group"` + `aria-labelledby`（label 独立可读）+ `data-param-name/mutability` | ✅ |
| 4 | 分组折叠 | `ParamGroup.tsx:39-46`：`<h3><button aria-expanded aria-controls>`；测试 `:54-65` | ✅ |
| 5 | 标题层级 | `Panel` = `section[aria-labelledby]`+`h2`（`primitives/Panel.tsx:80,106`）；`InspectorSection` = `section[aria-labelledby]`+`h3`（`:35-48`）；测试 `:353` 断言 ≥3 个 h3 | ✅ |
| 6 | 表格语义 | 惯量张量 `<table>` + `<caption class="sr-only">`（`MassProperties.tsx:222-228`） | ✅ |
| 7 | 实时播报 | pending `role=status aria-live=polite`（`ParamsPanel.tsx:126-136`、`ParamRow.tsx:274-283`）；错误 `role=alert`（`primitives/ErrorState.tsx:52`，测试 `:186`） | ✅ |
| 8 | 多选行 | `FaceDetails.tsx:193-204` / `EdgeDetails.tsx:150-160`：`aria-pressed` + 完整 `aria-label`（含类型/面积/长度/点击说明） | ✅ |
| + | Tabs | `InspectorPanel.tsx:224-237` + G0 `Tabs`（`role=tablist/tab/tabpanel`、`aria-controls/labelledby`）；测试 `:335-343` 断言 hidden 翻转 | ✅ |

**缺陷（P2-8）**：`ParamToolbar.tsx:69-105` 的"设计表/重置"是 `disabled` + 原因只在 `title`/`aria-label`。原生 `disabled` 按钮**不可聚焦**，键盘与读屏用户拿不到禁用原因（标题只对鼠标悬停可见）；文件头注释自称"disabled with the **visible** reason"，但页面上没有可见原因。与 03 §6.2 "禁用原因必须可感知"不符。
**次要点（P3）**：每行一个 `role=status` 在重建期间会产生 N 条重复播报；`InspectorSection` 的 heading id 由标题生成（`InspectorSection.tsx:34`），同屏重复标题会撞 id。

### 3.5 与外壳 / 后续集成：有条件通过

- **自包含**：30 条测试全部在**裸 jsdom、无 Provider** 下渲染（`ParamsPanel.test.tsx:44`、`InspectorPanel.test.tsx:68`），证明不依赖 `AppProviders`；源码 import 清单无 `layout/**`、`commands/**`（§2.4）。`useT/useUiText` 是模块级 locale 订阅，不是 context。✅
- **`registerPanel` 接入形状**：G1 契约 `src/layout/panelApi.ts` 验证：`PanelRegistration.title: string` 为**必填**（`:51`），`titleKey?` 只是可选（`:55`），`normalize()` 无条件使用 `input.title`（`layout/panelApi.ts:131`）。REPORT §9.2 的片段只给了 `id/titleKey/icon/order/component`，**缺 `title` → 按片段粘贴过不了 tsc**（P2-6）。除该字段外，槽位 `"right"`、`icon:"SlidersHorizontal"`（`layout/iconRegistry.ts` 已注册）、`embedded` 裸渲染约定（`PanelHost.tsx:107` 单面板直接 `panel.render()`，SideDock 提供 `h2` 标题）均核对可行。
- **G7 历史事务 seam**：`ParamsPanel.onCommitParameter(name,value)` 存在且是唯一提交静脉（`ParamsPanel.tsx:46,87`），一次事务一次回调（实测次数）。G7 可用"调用前快照 `sourceCode` → 调默认 `updateParameterValue` → 压栈"包住；但 seam **只给 name/value**，不含 old value/span，且若替换则不落库——需在接线文档里写明"包装器内部必须调 store"，否则参数会静默不生效。seam 可用性：**可用（有条件）**。
- **面板未挂载**：全仓 `grep InspectorPanel|ParamsPanel` 在 G5 之外 0 命中 → 尚未被 shell 注册（G7 职责，REPORT §9 已给挂载方案）。
- **边选择双源**（P2-10）：G3 已落地 `viewportStore.selectedEdgeIds`，视口拾取走 `Viewport3D.tsx:202-203 → setSelectedEdgeIds`；而 G5 读的是自己的 `features/inspector/store/selectionStore.ts`，**没有任何生产者** → 集成后"边元数据"面板不可达。REPORT §⑧-3 已登记 pending，但措辞"G3 正在并行开发"已过时，实际是**必做的集成动作**（G7 把 `onEdgeSelectionChange` 接到 `useInspectorSelectionStore.toggleSelectedEdge`，或把 G5 改用 `viewportStore`）。
- **面选择**：G3 侧已接 `onToggleFace → cadStore.toggleSelectedFaceId`（`Viewport3D.tsx:183`），G5 读 cadStore —— 契约一致，✅。

### 3.6 纪律：通过

见 §2.4 全表。补充：
- G5 源码对 G0 primitives 只 import 不改；`design/contracts.ts`、`StatusPill.tsx`、`i18n/*` 的当前 diff 内容是 G0 六态补丁（`StatusKind` 增加 `library-only/absent`，C12），与 G5 无因果关系。
- 旧 `AutoParamPanel.tsx` 与其 2 条测试**原样保留且仍绿**（全树 510/510 中包含 `workbench.test.ts` 56 条）。
- 未跑 cargo、未改 dist/完整性清单、未 commit。
- 规模 4,359 行 ≈ 计划 1.4k 的 3.1 倍（REPORT 已如实披露，无隐瞒，但属规模超标，见 §⑤-5）。

### 3.7 报告准确性：有条件通过

**做得好的部分（实测全部成立）**：27 文件/4,359 行逐文件行数完全一致；30 条测试名逐字一致；§2 字段来源表逐字段可在契约/Rust 找到；§7 的三个日志文件存在且内容与正文一致；§⑧ 12 条未覆盖项（设计表、重置、材料密度、虚拟化、单位全局切换、i18n 入典、testid 迁移、后端 N4…）如实声明而非隐藏；§10.5（防御式 reader 的理由）实测成立。

**不成立的具体断言（P2-7：7 处实质 + 1 处行号偏差，逐条）**：
1. §2.4 "未知枚举 → …按只读处理" —— 实际**可编辑**（`paramFormat.ts:135`），见 P1-1。
2. §2.1 "仅在 `surface_kind=Cylinder` 或字段非 null 时显示" —— 对 `undefined` 不成立，见 P1-2。
3. §2.2 / §10.6 "空数组 → 不可用（不显示 0 个）" —— 仅单选网格成立；多选行显示"0 个相邻面"，见 P2-1。
4. §2.4 "标签：空则显示 `name`" —— `ParamRow.tsx:169-171` 直接渲染 `label`，**无回退**（现网 Rust `ast.rs:272` 恒 `label=name` 故不触发，但声明本身与代码不符）。
5. §9.2 "已按冻结契约写集成片段" —— 缺必填 `title`，片段不可编译，见 P2-6。
6. §7.1 把当时 3 个 tsc 错归因于"G1/G3/G4/G6"，但 `src/commands/**` 是 **G2** 写域（计划 §5 表）——归因漏 G2。
7. §6.1 #7 "源码含 `120.000mm → 150.000mm` 重写" —— 实际断言是 `state.sourceCode` 含 `param body_length = 150.000mm`（`ParamsPanel.test.tsx:132`），描述过强。
8. §4.2 引用 "`workbench.test.ts:797-836`" —— 实际 describe 块约在 800–836 行（偏移 3 行，无实质影响）。

---

## ④ 问题分级

> 定义：**P0** = 假工程数值 / 数据损坏 / 测试红 / 红线违规（阻断）；**P1** = G7 集成前必修（诚实性或语义自相矛盾且可达）；**P2** = 应修（可达但不影响核心数字，或报告与代码不符）；**P3** = 建议。

### P0（0 条）
无。

### P1（2 条，必修）

- **P1-1 `mutability_kind` 未知枚举被当作可编辑，徽标却声明"已按只读处理"（自相矛盾的安全/诚实缺陷）**
  - 证据：`src/lib/paramFormat.ts:134-136`（`return kind !== "CompoundExpression"` → 一切未知值均为可编辑）；`src/features/params/MutabilityBadge.tsx:63-69`（fallback 文案"契约返回了未识别的 mutability_kind，**已按只读处理**"）；`ParamRow.tsx:77,196-197`（`readOnly={!editable}`、`stepper={editable}`）；REPORT §2.4 同样声称按只读处理。
  - 影响：一旦后端新增/拼错枚举（reader 与徽标都显式为这种情形做了 fallback），用户会看到一个自称"只读"、实际可改写源码 span 的控件——正是 03 §5.3 要避免的"用户不知道自己在改什么"。
  - 修法：`isParamEditable` 改为白名单（`DirectLiteral` / `SingleParamRef`）；或把 fallback 文案改成"未知可变性，按可编辑但谨慎处理"并补一条 unknown-kind 渲染 + `readOnly` 的单测。

- **P1-2 圆柱半径行对 `undefined` 误判，给平面面渲染"不可用（内核未返回圆柱半径）"**
  - 证据：`src/features/inspector/FaceDetails.tsx:83`（`kind === "Cylinder" || face.cylinder_radius_mm !== null`）；`FaceMetadataContract.cylinder_radius_mm?: number | null`（`types/contracts.ts:51`）；离线 mock provider 的平面面字面量**省略该键**（`providers/aerospaceValveMockProvider.ts:146-158`），骨架 mesh 带 `triangle_face_ids`（同文件 `:57`），离线 demo 切到 step-0 后拾取面 F2 可达。
  - 影响：对非圆柱面陈述"内核未返回圆柱半径"，是把"该字段不适用"说成"内核失败"；与 REPORT §2.1 声明相反。
  - 修法：`face.cylinder_radius_mm != null`（或 `typeof === "number"` 判定）；补一条"平面面无该键 → 不渲染半径行"的测试（现测试 2 只用 `null`，覆盖不到 undefined）。

### P2（10 条）

- **P2-1** 多选边的行内"`N 个相邻面`"在空/缺数组时渲染 **"0 个相邻面"**（`src/features/inspector/EdgeDetails.tsx:175-180`）；与单选网格 `:63-66`（正确显示不可用）及 REPORT §2.2/§10.6 直接矛盾。修：与单选同口径显示"不可用（内核未返回相邻面）"。
- **P2-2** 只有 stale 选中时，`SelectionSummary` 同时显示"已选对象在当前快照中不可用"（`:85-86`）与 **"尚未选择对象。"**（`:117-120`）——后者为假消息（确实选了、只是重建失效）；应仅在 `missingTotal===0` 时显示该句。
- **P2-3** 未知 `density_source` 枚举值渲染 **绿色 `live`** 药丸（`src/features/inspector/MassProperties.tsx:125,195`），文本回退为"内核未返回密度来源（X）"；应 `unknown`。`snapshotExtras.ts:45` 显式允许 `| string`，说明该分支被设计过但状态映射没跟上。
- **P2-4** EN 语言下"不可用"包装仍是中文：`src/lib/measureFormat.ts:121,126` 硬编码 `不可用（…）`，调用方传入的是已本地化 reason → 英文界面出现 "不可用（the kernel did not return …)"；REPORT §⑤"行内 zh/en 对 + useLocale 订阅"只部分成立。另 `MassProperties.tsx:254` 的 `"不可用（原因）"` 读起来像未替换的占位符。
- **P2-5** 失败无回滚 + `lastError` 归因过宽：03 §5.4 明确要求"evaluate 失败时参数值回退到原值并提示未应用"。实际 `store/cadStore.ts:333-339` 先乐观改 `parameters`，失败 `:473-478` 只置 `lastError`（源码已改、UI 显示新值、几何仍旧）——G5 只用一句话披露"数值可能尚未生效"（`ParamsPanel.tsx:116-119`），可接受但不满足 §5.4，且 §⑧ 未登记该未覆盖项。另外 `lastError` 是全局错误：连接/导入/导出失败都会让参数面板显示"**参数重建失败**"（`ParamsPanel.tsx:113-124`），归因不诚实。修：区分"参数写回失败"事件源，或标题改为"最近一次重建失败"。
- **P2-6** REPORT §9.2 `registerPanel` 片段**缺必填 `title`**（`src/layout/panelApi.ts:51` 必填、`:131` 无条件使用），按片段粘贴无法通过 tsc；"已按冻结契约写集成片段"不成立。修：片段加 `title: "属性检查器"`（或由 G1 把 title 也改为可选——但那是 G1 的契约变更）。
- **P2-7** 报告准确性 7 处不成立（逐条见 §3.7）：未知 mutability 只读、圆柱半径条件、不显示 0 个相邻面、空 label 回退 name、registerPanel 片段、tsc 归因漏 G2、§6.1 #7 描述过强。修：随 REVIEW 一并纠正 REPORT，避免 G7 依据错误描述验收。
- **P2-8** a11y：设计表/重置的**禁用原因不可感知**（`src/features/params/ParamToolbar.tsx:69-105`，disabled + title/aria-label；disabled 元素不可聚焦），文件头注释还自称 "visible reason"。修：可见原因文本或 `aria-disabled`+可聚焦+`aria-describedby`。
- **P2-9** raw 文本缓存会否决一次合法键盘步进：先键入越界值（如 999）不提交，再按 ↑，`ParamRow.tsx:122-135` 用旧 raw 判定越界 → 合法步进值 120.5 被拒并误报"超出参数契约范围"（`rawInputRef` 未在 `applyStep` 路径清除）。修：在 keydown 步进路径先清 raw，或把越界校验绑定到"文本提交"而非所有 onChange。
- **P2-10** 边选择双源、G5 侧无生产者（集成风险，详见 §⑤-2）：G3 写 `viewportStore.setSelectedEdgeIds`（`src/features/viewport/Viewport3D.tsx:202-203`），G5 读 `features/inspector/store/selectionStore.ts`；REPORT §⑧-3 已声明 pending，但 G7 必须显式接线，否则"边元数据"整块不可达。

### P3（建议，不阻断）

1. `inertia_unavailable_reason` 在快照 payload 中永不存在（Rust 仅 `MassPropertiesContract` 有），`snapshotExtras.ts:119-120` 第一优先读取是死分支；有 `?? mass_property_note` 兜底，功能正确。
2. `selectors.ts:151` 用 `edge.convexity || "Any"` 把缺失凸性合成为"未分类"，与"不合成"原则轻微相悖。
3. `InspectorSection.tsx:34` 用标题生成 heading id：同屏两个同名分区会重复 DOM id（中文标题进 id）。
4. `formatQuantity` 的 reason 与包装重复：`FaceDetails.tsx:187-191` 渲染出"不可用（面积不可用）"。
5. 03 §5.5 的"行内输入 `2in` 自动换算"未支持（G0 NumberInput 也不支持），REPORT §⑧ 未登记。
6. 每行 pending 各自 `role=status`，重建时 N 条重复播报；面板级一条已足够。
7. 契约必填数组缺失（`adjacent_face_ids` 等）会抛错而非降级（契约必填，概率低）。
8. 报告 §4.2 行号 797-836 与实际的 ~800-836 轻微偏差。

---

## ⑤ 集成风险

1. **`registerPanel` 片段不可编译（P2-6，见上）**：G7 照抄会直接 tsc 失败。这是"集成形状可行"与"文档可用"之间的差距，必须修文档或加 `title`。
2. **边元数据不可达（P2-10）**：G3 已用 `viewportStore`，G5 用本地 store；两者形状接近（`selectedEdgeIds`/toggle）但**没有桥**。G7 必须二选一接线，否则"边元数据 + 拖选边"在成品里是死功能。REPORT §8-3 已声明，但当前 G3 已落地，等待不再是理由。
3. **面板未挂载**：`App.tsx`/`layout/**` 目前没有 import `InspectorPanel`/`ParamsPanel`（全仓 grep 0 命中）。G7 挂载时注意：`SideDock` 已提供唯一 `h2` 标题行（`PanelHost.tsx:107` 单面板裸渲染），**必须用 `embedded`**，否则双标题；且左 dock 的固定标题是"特征树"，参数面板放左侧时若只有它一个 panel 会顶着"特征树"标题（应在 tab 组里与 G4 树并存，或注册到右侧 inspector 的 `paramsSlot`）。
4. **被并行修改的依赖**：审查期间 G0 补丁落地到 `primitives/NumberInput.tsx`（新增 `emit()` 去重：`next === value || next === lastCommittedRef` 时不回调）。G5 的"越界不 clamp"依赖 `onChange` 在 clamp 后仍被调用：**当参数已处于边界值**（如 max=250）时键入 999 → 原语 clamp 回 250 == 当前值 → `emit` 抑制 → G5 的原始文本校验永不执行 → **静默无报错**（显示仍是 250，不产生假数据，但违反"越界就地报错"的字面承诺）。建议 G5 把越界校验前移到捕获阶段（keydown/blur 读 raw）或 G0 暴露 `onRawCommit`。这条同时说明 G5 的 30 条测试对 G0 行为变化**不够敏感**（无一条覆盖"边界值 + 越界输入"）。
5. **规模与覆盖面**：4,359 行（计划 1.4k）里纯格式化/选择器（`paramFormat`/`measureFormat`/`selectors`/`snapshotExtras`/`paramsSelectors`）**没有直接单测**，只靠组件测试间接覆盖；诚实性最关键的 `formatQuantity/hasUsableDirection/formatBboxSize/formatParamTolerance` 的边界（`1e-9` 阈值、负尺寸、单边公差）无直测。P1-2 正是这类盲区（测试只用了 `null`，没用 `undefined`）。
6. **G7 历史 seam 语义**：`onCommitParameter` 是**替换**而非**包装**默认写入口；G7 的包装器内部必须自己调用 `updateParameterValue`，否则参数静默不生效。REPORT §9 文档需把这一点写成显式约束。
7. **i18n 双轨**：G5 的 zh/en 内联对集中在 `lib/uiText.ts`，G7 若要收口进 `i18n/*` 是 1:1 提升（报告已说明）；但 P2-4 的"不可用"包装是 `lib/measureFormat.ts` 的硬编码，**提升词条也修不掉**，要单独改格式化层。

---

## ⑥ 结论

**WP-G5 判定：有条件通过（Conditional Pass）。**

- **核心成立（可验收的强项）**：质量/惯量/密度三块是**真数据 + 真理由**：`density_source=AssumedDefault` 的 degraded 披露、`inertia=null` 的后端原因原文、缺质量通道的显式说明、缺快照的 Skeleton，均逐字核对到 Rust 契约与两后端填充点；参数编辑是**一次事务**（3 次拖动 → 1 次提交实测）、越界不提交、三态/公差/重建中/错误展示齐全；27 文件/4,359 行/30 测试/字段来源表与实测完全一致；纪律零违规。
- **必须修（2 条 P1）**：① 未知 `mutability_kind` 实际可编辑却自称只读（诚实性自相矛盾）；② 平面面因 `undefined !== null` 被渲染"圆柱半径 不可用"（对内核的错误陈述）。
- **应修（10 条 P2）**：1 处把空数组显示为 0、1 处自相矛盾的选择摘要、1 处未知密度来源显示绿灯、EN 包装中文、失败无回滚 + `lastError` 归因、报告 7 处断言不成立、禁用原因 a11y 不可达、raw 缓存否决键盘步进、边选择双源未接线。
- **通过条件（G7 前）**：
  1. 修 P1-1、P1-2 并各补 1 条单测（unknown mutability readOnly；plane face 无 `cylinder_radius_mm` 键）；
  2. 修 P2-1…P2-4 的诚实性/文案项；P2-9 交互项；
  3. 修正 REPORT 的 7 处不成立断言（至少改 §2.1/§2.2/§2.4/§10.6/§9.2/§7.1），避免 G7 按错误描述验收；
  4. 接线：`registerPanel` 片段补 `title`、边选择桥接、面板以 `embedded` 挂载并复跑双标题检查；
  5. **重跑全树门禁**：`tsc --noEmit` 0 错（当前 1 错在 G2 `commands/catalog.ts`，与 G5 无关）、`vitest run` 全绿（当前 510/510）、`vite build` + 清单 + 离线门禁按 G7 流程重跑。
- 未发现 P0，未发现伪造工程数值、数据损坏或红线违规。

---

*本审查只读取代码与实测输出；未修改任何源码，未 commit。*

---

## ⑦ 修复后复审（2026-12-09 02:14，P1 复核；不改 ① 原判定）

### 7.1 复审方法与实测

- 按要求只做前端只读验证：`tsc --noEmit` → **0 错（无输出）**；`vitest run src/features/params src/features/inspector` → **2 files / 30 tests 全绿**（02:14:58）。
- 未跑 `vite build` / `cargo`（三构建门禁在后台）；Lead 报告的"全仓 64 文件 / 537 用例全绿"未独立复跑，仅记录。
- **修复归属更正（记录事实）**：`git show --stat 4cb334e` **不包含** `lib/paramFormat.ts` / `inspector/FaceDetails.tsx`；两处修复实际随集成提交 **`fb806e1`**（2026-12-09 00:25）落库（`git log -- <两文件>` 仅 `fb806e1`）。功能上已在 HEAD 生效，但 Lead 所称"提交 `4cb334e` 的修复"在提交号上不成立，审计记录应更正。

### 7.2 P1-1 复核（mutability 未知态）：**可关闭**

| 项 | 复核结果 |
|---|---|
| 代码 | `src/lib/paramFormat.ts:134-138` 已改白名单：`return kind === "DirectLiteral" || kind === "SingleParamRef"`；注释明确"unknown future kind must be treated as read-only" |
| 行为一致性 | 唯一两个消费点均随之为只读：`ParamRow.tsx:77`（→ `readOnly`、`stepper=false`、无滑杆）、`paramsSelectors.ts:61,113`（计入 `readOnlyCount`）；`MutabilityBadge.tsx:63-69` 回退文案"已按只读处理"现与实现一致 |
| 有效性 | 合法三态行为不变（DirectLiteral/SingleParamRef 仍可编辑，CompoundExpression 仍只读），无回归面 |
| 回归测试 | **未补**（原通过条件 1 要求补 1 条 unknown-kind 单测；测试数仍 13+17）→ 记 P3-a |

### 7.3 P1-2 复核（圆柱半径 `undefined`）：**可关闭**

| 输入组合 | 修复后行为 | 结论 |
|---|---|---|
| `Cylinder` + `null` | 行显示 + "不可用（内核未返回圆柱半径）" | 保留原语义（既有测试 2 仍绿） |
| 非圆柱 + `undefined` | **不渲染半径行** | 原假不可用行消除（离线 mock 平面面路径） |
| 非圆柱 + 数字 / `Cylinder` + 数字 | 行显示 + 数值 | 不隐藏真实数据 |

- 证据：`src/features/inspector/FaceDetails.tsx:83` = `kind === "Cylinder" || face.cylinder_radius_mm != null`；`radiusAvailable` 的 finite 判定未动。
- 回归测试：**未补**"平面面无该键 → 不渲染"用例（mock 平面面可直接覆盖，成本低）→ 记 P3-a。

### 7.4 mutability 三态 vs G0 `StatusKind` 用词：一致（语义），未统一（字面），不阻断

- G0 六态词表（`design/contracts.ts` + `i18n/zh-CN.ts:148-153`）：`正常 / 已降级 / 已拒绝 / 仅库级 / 未实现 / 未结算`（en：Live / Degraded / Refused / Library only / Not implemented / Unsettled）。
- G5 mutability 是**可编辑性维度**（`可编辑 / 引用（谨慎） / 表达式（只读）`），与 StatusKind 的**诚实性维度**不同轴；G5 未把它包装成 `StatusPill`，不存在"未知被涂绿"或状态词误用 → **不冲突**。
- 唯一交叉点是 unknown：G5 回退"未知可变性 / Unknown mutability"（`MutabilityBadge.tsx:65-66`），G0 对应词是"未结算 / Unsettled"。03 §6.2 硬规则 4 允许 `未结算/未接线/未知` 三种写法，且徽标为中性灰（`ring-separator`，非绿）→ **满足未知默认灰的要求**。字面统一可留给 G7 i18n 收口，不构成 P2。
- 新观察（P3-b）：白名单修好后，未知 kind 已只读，但只读**归因文案**仍写"由表达式派生"：`ParamRow.tsx:239-243`"由表达式派生，无滑杆（只读）"、`ParamGroup.tsx:56-66`"N 项由表达式派生（只读）"——对未知态是错误归因，建议改为"不可编辑（可变性未知）"。

### 7.5 剩余 P2（对 §④ 十条逐条复核）

| 编号 | 现状 | 证据/说明 |
|---|---|---|
| P2-1 多选行"0 个相邻面" | **仍在** | `EdgeDetails.tsx:175-180` 未改 |
| P2-2 stale 选中同时显示"尚未选择对象" | **仍在** | `SelectionSummary.tsx:86,119` 未改 |
| P2-3 未知 `density_source` 渲染绿色 live | **仍在** | `MassProperties.tsx:195` 未改 |
| P2-4 EN 下"不可用（…）"包装中文 | **仍在** | `measureFormat.ts:121,126` 未改 |
| P2-5 失败无回滚 + `lastError` 归因"参数重建失败" | **仍在** | `ParamsPanel.tsx:113-124` 未改；集成未传 `onCommitParameter`（`WorkbenchRuntime.tsx:45` 无 props），`cadStore` 无回滚 |
| P2-6 `registerPanel` 片段缺必填 `title` | **降级为文档残留** | 真实集成已用 `title:"属性"`（`WorkbenchRuntime.tsx:106-111`）可编译；仅 REPORT §9.2 片段仍错 |
| P2-7 REPORT 断言不成立 | **部分消解** | 未知 mutability / 圆柱半径两条因本次修复**变为正确**；剩 5 处实质（0 个相邻面、空 label 回退 name、registerPanel 片段、tsc 归因漏 G2、§6.1 #7 描述）+ 1 处行号偏差 |
| P2-8 disabled 禁用原因不可感知 | **仍在** | `ParamToolbar.tsx:69-105` 未改 |
| P2-9 raw 缓存否决一次键盘步进 | **仍在** | `ParamRow.tsx:122-135` 未改 |
| P2-10 边选择双源未接线 | **仍在** | 生产仍无写者：G5 读本地 store（`InspectorPanel.tsx:82-83`），G3 只写 `viewportStore`（`Viewport3D.tsx:202-203`） |

### 7.6 复审判定

- **P1-1：关闭 ✅。P1-2：关闭 ✅**（代码层面两处修复正确，`tsc` 0 错 + G5 30/30 绿；原缺陷均消除且无合法路径回归）。
- **原判定不变：WP-G5 仍有条件通过（Conditional Pass）**。剩余条件＝§7.5 的 P2（其中 P2-1/P2-2/P2-3/P2-4 属诚实性、P2-10 属集成、P2-6/P2-7 属文档），外加两条 P3（P3-a 缺回归测试、P3-b 只读归因文案）。
- 本次复审未修改任何代码、未 commit；只追加本节。

