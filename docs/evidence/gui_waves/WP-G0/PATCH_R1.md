# WP-G0 · REVIEW 整改记录（PATCH-R1）

| 项 | 值 |
|---|---|
| 整改对象 | 审查报告 `docs/evidence/gui_waves/WP-G0/REVIEW.md`（对象 commit `5a948c9`，基线 `7a9e579`） |
| 整改者 | `wp-g0b`（仅修改 G0 写域，未触碰并行 WP 的 `src/features/**`、`src/commands/**`、`src/layout/**`、`src/api/**`、`App.tsx`） |
| 日期 | 2026-12-08 |
| 起点 HEAD | `cb37530`（`tools/ui_gate` 追加提交；G0 路径 `5a948c9` 之后零改动） |
| 实测环境 | Windows 11 + MSYS bash；node v24.21.0；pnpm 11.28.5；vitest 2.1.9；vite 6.4.6；python 3.12；`tsc --noEmit` `strict: true` |
| 结论 | **C1–C4、C6 已修（含回归测试与脚本断言）；C5 已由 Lead 完成；C7 已修（口径 + 私拷 + 台账）** |
| 新增测试 | **14 条 / 2 个新文件 + 2 个既有文件追加**（G0 定向 16 文件 81 条全绿） |
| 新增脚本 | `tools/ui_gate/check_ui_tokens.py`（离线：真实 Tailwind 编译 + 源码扫描 + 产物 CSS 断言） |

> 本文件只记录整改事实与可复跑证据；`REPORT.md` 的 4 处口径偏差已同步修正，并在其末尾追加
> `## REVIEW 整改记录（PATCH-R1）` 一节。

---

## 0. C1–C7 状态

| 条件 | 对应问题 | 状态 | 落点 |
|---|---|---|---|
| C1 | P1-1 缺 `text-num` / `text-body-em` token | **已修** | `tokens.css:141-164`、`tailwind.config.js:144,187`、`tailwind.css:139-144` |
| C2 | P1-2 `fill`/`selection` alpha 修饰符不生效 | **已修（方案 b）** | `tokens.css:55,60`、`tailwind.config.js:44,63`、`Table.tsx:177-178`、`tools/ui_gate/check_ui_tokens.py` |
| C3 | P1-3 Dialog/Popover 焦点被抢 | **已修 + 2 条回归测试** | `Dialog.tsx:92-147`、`Popover.tsx:67-90` |
| C4 | P1-4 NumberInput 重复/空提交 | **已修 + 4 条回归测试** | `NumberInput.tsx:147-158`(ref+emit)、`:160-183`(commit/applyStep)、`:213-240`(scrub) |
| C5 | P1-5 能力状态词表 6 态 | **已由 Lead 完成**（本补丁不改 `contracts.ts` 内容） | `contracts.ts:61-98`、`i18n/{zh-CN,en}.ts`、`StatusPill.tsx` |
| C6 | P1-6 低质量档降级不落地 | **已修 + 2 条脚本断言（12 条规则级断言的一部分）** | `tokens.css:95-100,356-411`、`tailwind.css:63-89`、`base.css:163-178` |
| C7 | P2-1/P2-2 + REPORT 4 处口径 | **已修** | `design/tokens.ts:24`、`i18n/glossary.ts:14,165`、`REPORT.md` |

---

## 1. C1 / P1-1 · 补齐 `text-num` 与 `text-body-em`

**根因**：02 §3.2.2 定义了两档字阶，7 处组件已在使用，但 token 与 Tailwind 别名都不存在 → Tailwind 静默丢弃该工具类（产物 CSS 0 命中）。

**修复**

- `src/styles/tokens.css:141-146`：新增 `--text-body-em-size/-line/-tracking = 13px/16px/-0.08px`（紧跟 `body` 三件套）。
- `src/styles/tokens.css:158-164`：新增 `--text-num-size/-line/-tracking = 12px/16px/0px`。
- `tailwind.config.js:143-152`：`fontSize["body-em"] = [13/16/−0.08, weight 500]`。
- `tailwind.config.js:186-194`：`fontSize.num = [12/16/0, weight 400]`。
- `src/styles/tailwind.css:139-144`：`.text-num { font-variant-numeric: tabular-nums }`。**原因**：Tailwind 3 的 `fontSize` 插件只能产出 size/line-height/letter-spacing/weight，无法产出 `font-variant-numeric`；把 tabular 定义挂在同一个类上，`text-num` 才真正等于 02 的「12/16 + tabular-nums」。
- `src/design/tokens.ts:224,230`：TS 镜像同步 `fontSize.bodyEm` / `fontSize.num`（镜像完整性）。

**验证**

- 构建产物（真实 vite build）：
  `.text-num{font-size:var(--text-num-size);line-height:var(--text-num-line);letter-spacing:var(--text-num-tracking);font-weight:400}`
  `.text-num{font-variant-numeric:tabular-nums}`
  `.text-body-em{font-size:var(--text-body-em-size);…;font-weight:500}`（`logs/patch-built-css.log`）。
- 7 个使用点全部命中：`tools/ui_gate/check_ui_tokens.py` 的「font-step」扫描在 G0 域检查 7 处、全树 12 处（另 5 处来自 `src/features/**`、`src/layout/**` 的并行 WP，说明修复对下游立即生效），全部在产物 CSS 中存在。

---

## 2. C2 / P1-2 · `fill` / `selection` 的 alpha 修饰符

**采用方案 b（新增实色 tint token）**，理由：

1. `--fill-primary` 本身是 `rgb(0 0 0 / 0.06)`（自带 alpha 的完整色值）。改成三元组后 `bg-fill` 会变成**不透明黑**，现有 `bg-fill` / `hover:bg-fill-hover` / `bg-fill-press` 全部语义被破坏；要修回来得给每个调用点补 `/6`、`/9`、`/14`，是真正的高风险改动。
2. 方案 b 只新增两个只读 token，既有 `var(--fill…)` / `var(--selection…)` 用法零影响，且 `Table` 的两种状态各用一条直接的 class，可读性更好。
3. 02 §3.8 的配置本身就用完整色值（自相矛盾来源），方案 b 不需要改规范已冻结的 `fill`/`selection` 形状。

**修复**

- `tokens.css:55` `--fill-zebra: rgb(0 0 0 / 0.024)`（= `fill × 40%` 预混值）；`tokens.css:60` `--selection-tint: rgb(0 136 255 / 0.2)`（= `selection × 20%`）；dark 与首帧镜像块同步（`tokens.css:253,257 / 315,319`）。
- `tailwind.config.js:38-46`：`fill.zebra = var(--fill-zebra)`；`tailwind.config.js:59-67`：`selection.tint = var(--selection-tint)`（并在注释里写明「alpha 修饰符无法作用于完整色值」）。
- `Table.tsx:177-178`：`bg-selection/20` → `bg-selection-tint`；`even:bg-fill/40` → `even:bg-fill-zebra`（文件头 JSDoc 同步记录原因）。
- `design/tokens.ts`：`SemanticPalette.fillZebra/selectionTint` + 双主题取值 + `cssVars.fillZebra/selectionTint`。

**防回归脚本断言（离线）**：`tools/ui_gate/check_ui_tokens.py`

1. 扫描 `src/**/*.tsx`（先剥离注释，避免文件头里「反面示例」误报）里的 `selection/`、`fill/` alpha 类；
2. 用**仓库真实 tailwind.config.js** 编译一份 CSS（`vite` 同款 `postcss-import` 内联：tokens + base + tailwind 指令）；
3. 每个 alpha 类若不在产物 CSS 中即报错（G0 域直接失败；并行 WP 的域先给 warning，`--strict` 可升级为失败）；
4. 同时正向断言 `.bg-selection-tint{…}` / `.even\:bg-fill-zebra:nth-child(2n)` 必须存在。

**当前结果**：G0 域 0 处 alpha 类；全树仍有 8 处（4 个文件）**不属于本 WP 写域**——`src/features/editor/CodeEditorPanel.tsx:136,137,178`、`EditorGutter.tsx:51,52`、`src/features/timeline/TimelineTrack.tsx:81`、`src/features/tree/TreeRow.tsx:54,56`。这些是并行 WP 正在写的代码，同样是「类不生成 CSS」的真实缺陷；本补丁**不改他人文件**，已在 §10 上报 Lead 与对应 WP（脚本默认 warning + `--strict` 可拦 G7 前收口）。

---

## 3. C3 / P1-3 · Dialog / Popover 焦点失稳

**根因**：焦点管理 effect 依赖内联回调（`onClose` / `onOpenChange`），父层每次重渲染都会 cleanup（把焦点还给触发器）+ setup（把焦点抢回弹层第一个可聚焦元素）。G5 参数 sheet 里每敲一键丢一次焦点。

**修复**

- `Dialog.tsx:92-105`：新增 `onCloseRef`，用一条无依赖的 effect 同步最新回调（不在渲染期写 ref，避免 P2-11 那类渲染期副作用）；`Dialog.tsx:117` 键盘处理器走 `onCloseRef.current()`；`Dialog.tsx:146` 依赖改为 `[open]` 并写明原因。
- `Popover.tsx:67-77`：同样新增 `onOpenChangeRef`；点外关闭走 ref；`Popover.tsx:89` 依赖改为 `[open]`。

**回归测试**（新增，均在 G0 写域）

| 文件 | 用例 | 断言 |
|---|---|---|
| `TableDialog.test.tsx:145-190` | `Dialog > keeps focus inside a dialog input while the parent re-renders` | sheet 内受控输入连续 3 次输入（父层 setState 重渲染）后 `document.activeElement` 仍是该 input |
| `Popover.test.tsx`（新文件，2 条） | `focuses the panel on open and keeps focus in a field across parent re-renders` / `closes on Escape and returns focus to the trigger` | 同上 + Esc 关闭回焦触发器 |

**证据（先红后绿）**：`logs/patch-regression-proof.log` —— 把两处依赖临时改回 `[open, onClose]` / `[open, onOpenChange]` 后两条焦点用例 **× 失败**；恢复后 19/19 绿。

> 说明：jsdom 不会因 click 聚焦按钮，用例里显式 `trigger.focus()` 后再 click（与真实浏览器一致），否则旧代码的 cleanup 没有可回焦对象，缺陷在 jsdom 里不可见（第一版用例曾因此「假绿」，已修正）。

---

## 4. C4 / P1-4 · NumberInput 重复 / 空提交

**根因**：`commit()` 无条件 `onChange + onCommit`；Enter 提交后再 blur 会二次提交；Esc 还原后 blur 提交旧值；边界 ↑↓（clamp 后值不变）仍提交 —— G5 历史层会出现重复/空事务，与 JSDoc 的「one transaction」承诺不符。

**修复**（`NumberInput.tsx`）

- `:147-158` 新增 `lastCommittedRef`（随 `value` prop 同步）+ `emit(next)`：`next === value` 或 `next === lastCommittedRef.current` 时直接返回（仍重置 draft/清错误）。
- `:160-175` `commit()` 改为「先写 draft、再 `emit`」；`:177-183` `applyStep()` 同改。
- `:213-240` 拖拽 scrub：`next === value` 时不重复 `onChange`；`endScrub` 以 `startValue` 判断（`:236`），纯点击不拖不产生事务。
- 同步更新 `onChange` / `onCommit` 的 JSDoc 契约（只对真实变化触发；一次用户动作 ≤ 1 次提交）。

**回归测试**（`NumberInput.test.tsx:105-176`，4 条）

| 用例 | 断言 |
|---|---|
| Enter → blur 只提交 1 次 | `onCommit` 1 次、参数 8；`onChange` 1 次；输入框显示 "8" |
| Esc → blur 0 次 | `onCommit` 0、`onChange` 0、值回到 7 |
| 边界 ↑ / ↓ 0 次 | max=10 时 ↑、min=0 时 ↓、以及 ± 按钮，`onCommit` 均为 0 |
| 正常编辑 blur 1 次（对照） | `onCommit` 1 次、参数 6 |

**证据（先红后绿）**：`logs/patch-regression-proof.log`（去掉变化检测后 3 条用例 ×；恢复后全绿）。

---

## 5. C6 / P1-6 · 低质量档与交互期真正降级

**根因**：`[data-quality="low"]` 只把 `--blur-*` 置 0；`blur(0px)` 仍会提升合成层并采样背景，不是 `none`。`[data-interacting="true"]` 只删 filter，没抬不透明度（62–86% 半透明面压 3D 视口，文字对比度不达标）。

**修复**

- `tokens.css:95-100`：新增不透明回退 token `--mat-solid-thin/regular/thick/popover`（light）；`tokens.css:281-284` dark 与 `:root:not([data-theme])` 首帧镜像同步（镜像块 45=45 条，与 dark 块逐条对齐）。
- `tokens.css:380-411`：把「隐式 token 换成实色」做成 `:root` 状态覆盖：
  - `:root[data-interacting="true"]` → `--mat-*-bg: var(--mat-solid-*)`；
  - `@media (prefers-reduced-transparency: reduce)` → 同一条回退（选择器写成 `:root, :root[data-theme="dark"], :root:not([data-theme])`，与主题块同 specificity 才能在深色生效）。
  - **为什么写在 `:root`**：若写成 `:root[data-interacting="true"] .mat-thin{}` 这种类选择器规则，Tailwind JIT 会在该材料类尚未被内容引用时把整条规则 tree-shake 掉（本补丁实测：`mat-thin` 当前未被任何组件使用，类选择器版本被移除，而 `mat-regular/thick/popover` 保留）。`:root` 元素选择器不受影响 → 降级承诺不会因为某个材料暂时没人用而静默失效。
- `tailwind.css:63-89`：低质量档与 reduced-transparency 的 filter 开关：
  `:root[data-quality="low"] .mat-thin,.mat-regular,.mat-thick,.mat-popover{backdrop-filter:none;-webkit-backdrop-filter:none;color:var(--text-primary)}`（0,2,0 specificity，压过 `.mat-*` 的 0,1,0）。
- `base.css:163-178`：交互锁同样 `backdrop-filter:none` + `color: var(--text-primary)`（提升文字对比）+ 只对 `background-color` 做 100ms 过渡（绝不改 blur 半径，遵守 §5.3）。

**断言**：① `tools/ui_gate/check_ui_tokens.py` 的 12 条规则级断言中含 5 条 P1-6 断言（低质量档 filter:none / 交互锁 filter:none / 交互锁实色回退 / reduced-transparency 实色回退 / `--mat-solid-*` 存在），对**真实 vite 产物** 12/12 通过；② vitest `token-contract.test.ts` 断言 TS 镜像 `matSolid*` 与 `cssVars`（双主题）。

---

## 6. C5 / P1-5 · 能力状态词表（已由 Lead 完成）

`StatusKind` 已由 Lead 在 HEAD 工作树扩展为 6 态（`live/degraded/refused/library-only/absent/unknown`）、`STATUS_KINDS`/`STATUS_LABEL_KEYS` 同步、`i18n/zh-CN.ts`+`en.ts` 新增 `status.libraryOnly`/`status.absent`、`StatusPill` 六态图形/文案落地。**本补丁按任务约束未改 `contracts.ts` 内容**，仅确认 `design/tokens.ts` 通过 `import type { ResolvedTheme } from "./contracts"` 复用契约（见 §7），不再有第二份主题/语言字面量。

---

## 7. C7 / P2 · 私拷、口径与写域台账

1. **P2-1 契约私拷**
   - `design/tokens.ts:24`：`export type ThemeName = ResolvedTheme`（原为 `"light" | "dark"` 私拷），保留对 `src/features/viewport/**`（G3）既有 `import type { ThemeName }` 的兼容，不触碰他人文件。
   - `i18n/glossary.ts:14,165`：`glossaryText(key, locale: Locale)`，`Locale` 从 `design/contracts` import（原为内联 `"zh-CN" | "en"`）。
2. **P2-2 写域台账**：`src/components/AppProviders.tsx` 与新增的 `tools/ui_gate/check_ui_tokens.py` 已补进 `REPORT.md` §1 写域行；说明它是 G0 全局壳必需文件、不与任何 WP 冲突。
3. **REPORT 4 处口径**（已改）：
   - 「29 个通用控件」→「28 个 primitive UI 模块 / 34 个导出组件」；
   - 「182 处声明」→「`5a948c9` 时 131 个唯一 token / 221 处声明（root 131 + dark 39 + 首帧镜像 39 + 低质量 8 + dark-low 4）；PATCH-R1 后 143 个唯一 token / 253 处声明（新增 12 个 token、32 处声明，含 interacting 4 条）」；
   - 「本 WP 未 commit」→「已提交 `5a948c9`，PATCH-R1 为工作树补丁」；
   - §10.5「Menu 消费 `CommandDescriptor`」→「`Menu` 消费 `MenuItemDescriptor`（`Menu.tsx:31-47`），G2 需一层 `CommandDescriptor → MenuItemDescriptor` 映射」。
4. **P2-9 记录**：`index.html` 在 `5a948c9` 里除 `lang` 外还移除了旧 `<html class="dark">` 与 body 的 slate 类（否则浅色主题永远被覆盖）——属**合理越界**，已在 REPORT 整改记录显式登记，G1 重排旧壳时按 token 密度处理。
5. **其余 P2（未在本补丁范围，维持 REVIEW 的建议）**：P2-3 Toast 嵌套活区、P2-4 fontFamily 字面量复制 / `backdropSaturate` 死配置、P2-5 字号语义名映射表、P2-6 discriminated union 强制 detail、P2-7 Menu `aria-disabled`、P2-8 Table 行 `aria-selected`/roving、P2-10 状态色 high-contrast、P2-11 Dialog 背景 inert / 渲染期副作用。推迟理由：均不阻塞 G1–G6 开工，且 P2-3/P2-7/P2-8/P2-11 会改组件行为或 a11y 语义，宜与对应下游 WP（G2/G4/G5/G7）一起验收，避免在 G0 补丁里引入未验证的行为变更。

---

## 8. 新增 / 修改的测试与脚本

| 文件 | 类型 | 条数 | 覆盖 |
|---|---|---:|---|
| `src/styles/token-contract.test.ts` | **新增** | 7 | P1-1 config 别名 + `text-num` 12/16 + `body-em` 500 + TS 镜像；P1-2 tint 别名 / 镜像 / Table 只用实色 token（含「注释剥离后不得出现 alpha 类」）；P1-6 `matSolid*` 镜像与 `cssVars` |
| `src/components/primitives/Popover.test.tsx` | **新增** | 2 | P1-3 Popover 焦点稳定 + Esc 关闭回焦 |
| `src/components/primitives/TableDialog.test.tsx` | 追加 | +1 | P1-3 Dialog 焦点稳定（父层重渲染不抢焦点） |
| `src/components/primitives/NumberInput.test.tsx` | 追加 | +4 | P1-4 Enter→blur 1 次 / Esc→blur 0 次 / 边界步进 0 次 / 正常编辑 1 次 |
| `tools/ui_gate/check_ui_tokens.py` | **新增脚本** | 12 条规则断言 + 2 类源码扫描 | P1-1「使用的字阶类必须在产物 CSS」；P1-2「selection/fill alpha 类不得静默丢弃」；P1-6 降级规则；`--css` 可直接对 vite 产物复验 |

增量：**14 条测试 / 2 个新文件**；G0 定向 16 文件 81 条全绿（原 67 + 14）。

---

## 9. 实测命令与结果（日志在 `docs/evidence/gui_waves/WP-G0/logs/`）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"
```

| 步骤 | 命令 | 结果 | 日志 |
|---|---|---|---|
| 类型 | `node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit` | **0 错，exit 0** | `patch-tsc.log` |
| 定向单测 | `… exec vitest run src/components/primitives src/styles` | **16 文件 / 81 条全绿** | `patch-vitest-directed.log` |
| 全树单测 | `… exec vitest run` | 61 文件 / 510 条：**509 绿 / 1 红**（红在 `src/commands/catalog.test.ts`，属并行 WP-G2 写域，见 §10） | `patch-vitest-full.log` |
| 生产构建（仓库外） | `… exec vite build --outDir /tmp/ui-build-g0b --emptyOutDir` | **成功**；CSS 51,444 B / JS 826.62 kB / 3.27 s | `patch-vite-build.log` |
| 产物 CSS 断言 | `grep` 上述产物中的 `text-num`/`bg-selection-tint`/`even:bg-fill-zebra`/`data-quality=low`/`data-interacting=true`/`prefers-reduced-transparency` | 全部命中（含逐条规则原文） | `patch-built-css.log` |
| 门禁脚本（产物 CSS） | `python tools/ui_gate/check_ui_tokens.py --css <vite css>` | **12/12 规则通过**；G0 域 0 违规；warning 仅列并行 WP 的 8 处 | `patch-ui-gate.log` §A |
| 门禁脚本（现编） | `python tools/ui_gate/check_ui_tokens.py --scope=g0` | **通过**（7 处字阶使用点全部命中） | `patch-ui-gate.log` §B |
| 先红后绿 | 临时还原 3 处缺陷 → 跑 3 个测试文件 → 恢复 | 修复前 **5 条 ×**，恢复后 **19/19 绿** | `patch-regression-proof.log` |

token 统计（`tokens.css`）：**143 唯一 / 253 处声明** = root 143 + dark 45 + 首帧镜像 45 + 低质量 8 + dark-low 4 + interacting 4 + reduced-transparency 4；dark 与镜像块仍逐条对齐（45=45）。

---

## 10. 全树已知红（**不是本补丁引入**）

| 项 | 现状 | 归属 | 处理 |
|---|---|---|---|
| `src/commands/catalog.test.ts > builds the context group from the live selection and marks measurement pending` | `TypeError: Cannot read properties of undefined (reading 'faces')`（`state.steps` 未就绪） | 并行 WP-G2（`src/commands/**`） | 本补丁不触碰；全树 `vitest run` 因此 509/510 |
| `src/features/editor/**`、`src/features/tree/**`、`src/features/timeline/**` 中 8 处 `bg-fill/*`、`bg-selection/*`、`selection:bg-selection/*` | Tailwind 不生成 CSS（选中/当前行高亮不可见） | 并行 WP-G3/G4（`src/features/**`） | 已由门禁脚本列为 warning 并上报 Lead：改用 `bg-selection-tint` / `even:bg-fill-zebra`，或在各自域内新增 tint token |
| JS chunk 826 kB > 500 kB 警告 | 并行 WP 的 feature 代码使单 chunk 增大 | G1–G6 集体 | 与 G0 无关；C8「单 chunk」仍满足，体积收益留 G7 |

> 本补丁自身的 3 个文件（`Dialog/Popover/NumberInput`）与全部 styles/design/i18n 改动**不在**上述红名单内；`tsc --noEmit` 在补丁后为 **exit 0**（并行 WP 此前的时间线类型错误在其自身修复后消失，本补丁未改其文件）。

---

## 11. 交给 Lead / G7 的两点

1. **G7 前跑一次**：`python tools/ui_gate/check_ui_tokens.py --strict`（把并行 WP 的 alpha 类升为失败）。这是 REVIEW §②「源码所用 Tailwind 类必须在产物 CSS 命中」的落地管线；也可用 `--css apps/workbench-ui/dist/assets/*.css` 直接对发布产物复验。
2. **`data-quality` / `data-interacting` 的开关仍归 G3**：本补丁只保证「一旦挂上属性，降级真实发生」；G3 接线时按 02 §5.3 在相机轨道/拖拽期间挂 `data-interacting`，弱 GPU 挂 `data-quality="low"`，G7 按帧时间验收。
