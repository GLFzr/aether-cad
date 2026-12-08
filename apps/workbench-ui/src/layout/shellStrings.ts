/**
 * AETHER-CAD · Shell-owned messages (WP-G1)
 * ============================================================================
 * WHY THIS FILE EXISTS
 *   `src/i18n/**` is frozen (WP-G0) and its 191 keys do not yet include
 *   shell-specific vocabulary (phases, dock placeholders, honest "not wired"
 *   reasons, status-bar zone labels). The shell therefore keeps its own small
 *   bilingual table here instead of inventing i18n keys or editing a frozen
 *   file.
 *
 *   MIGRATION (Lead, after i18n is unfrozen): move these keys into
 *   `src/i18n/zh-CN.ts` + `en.ts` and delete this module. Every key used by the
 *   shell is listed in WP-G1 REPORT §3 so the move is mechanical.
 *
 *   Rules kept identical to G0 i18n:
 *     - zh-CN default, en full mirror (missing English key = type error),
 *     - never throws; unknown keys resolve to the key itself,
 *     - React consumers subscribe through `useLocale()` so a language switch
 *       re-renders the shell.
 * ============================================================================
 */
import { useCallback } from "react";
import type { Locale } from "../design/contracts";
import { useLocale } from "../i18n";

const ZH = {
  /* document identity (AppBar) */
  "document.untitled": "未命名.aether",
  "document.unsaved": "有未保存的更改",
  /* quick actions */
  "appbar.info": "应用信息",
  "appbar.more": "更多",
  "appbar.palette": "命令面板",
  "about.body": "离线参数化 CAD 工作台",
  "about.mode": "模式",
  "about.endpoint": "内核端点",
  "about.locale": "界面语言",
  "about.wave": "产品默认构建（OCCT）· 内核能力以实时探测为准",
  /* honest "not wired" wording (plan §5.1 #5 / red line C12) */
  "command.notWired": "命令层将由 G2 接入",
  "command.notWiredHint": "命令总线（commandBus）尚未注入，所有命令保持禁用并显示原因。",
  "command.failed": "命令执行失败",
  /* labels missing from the frozen i18n table */
  "label.gear": "齿轮",
  "label.thread": "螺纹",
  "label.interference": "干涉检查",
  "label.dfm": "DFM 检查",
  /* work phases */
  "stage.model": "建模",
  "stage.assemble": "装配",
  "stage.inspect": "检查",
  "stage.deliver": "交付",
  "stage.aria": "工作阶段",
  /* menubar / command bar / status bar regions */
  "menubar.aria": "主菜单",
  "commandbar.aria": "命令区",
  "commandbar.stageAria": "工作阶段",
  "commandbar.collapse": "收起命令区",
  "commandbar.expand": "展开命令区",
  "statusbar.aria": "状态栏",
  /* status-bar zones */
  "status.latency": "延迟",
  "status.stepsLabel": "步数",
  "status.stepsUnit": "步",
  "status.stepsUnknown": "步数 —",
  "status.unitLabel": "单位",
  "status.coordinatesLabel": "坐标",
  "status.coordinatesUnknown": "坐标 —",
  "status.selectionLabel": "选择",
  "status.facesUnit": "面",
  "status.edgesUnit": "边",
  "status.selectionTitle": "面选择来自整型选择集；边缘选择由 G3 视口接入后启用",
  "status.watertightLabel": "水密",
  "status.warningsLabel": "警告",
  "status.warningsUnknown": "警告 —",
  "status.messageLabel": "消息",
  "status.noMessage": "—",
  "status.loadingMock": "正在加载离线模拟数据…",
  "status.backendError": "连接失败",
  "status.mockDetail": "离线模拟数据（非内核结果）",
  "status.liveDetail": "延迟 —",
  /* docks (design-history / inspector / timeline) */
  "panel.timelineTitle": "时间线",
  "panel.timelineShort": "时间线",
  "panel.timelineEmpty": "还没有可回放的步骤",
  "panel.timelineEmptyDesc": "运行一次求值或打开模型后，每一步的构造快照都会出现在这里。",
  "panel.leftEmpty": "还没有构造历史",
  "panel.leftEmptyDesc": "运行一次求值或打开模型后，每一步快照都会显示在这里，可点击回看或预览回滚。",
  "panel.rightEmpty": "未选择对象",
  "panel.rightEmptyDesc": "在视口中点选面/边，或从特征树选择，即可查看几何属性、质量属性与参数。",
  "panel.filter": "过滤",
  "panel.refresh": "刷新",
  "panel.filterPending": "尚未接入：面板内过滤将随特征树搜索提供（当前请用 ⌘K 搜索命令）",
  "panel.refreshPending": "尚未接入：重新求值请用「建模 > 重建」或 ⌘K 搜「重建」",
  "panel.collapseLeft": "收起设计历史",
  "panel.expandLeft": "展开设计历史",
  "panel.collapseRight": "收起属性检查器",
  "panel.expandRight": "展开属性检查器",
  "panel.collapseTimeline": "收起时间线",
  "panel.expandTimeline": "展开时间线",
  "panel.timelineTrack": "时间线步进位置",
  "panel.registeredAria": "已注册面板",
  /* menu-only local groups (Appearance / panels / language) */
  "menu.theme": "主题",
  "theme.light": "浅色",
  "theme.dark": "深色",
  "theme.system": "跟随系统",
  "menu.density": "密度",
  "density.compact": "紧凑",
  "density.regular": "常规",
  "menu.panels": "面板",
  "menu.panelLeft": "设计历史面板",
  "menu.panelRight": "属性检查器面板",
  "menu.panelTimeline": "时间线面板",
  "menu.language": "界面语言",
  "language.zh": "中文（简体）",
  "language.en": "English",
  /* misc */
  "viewport.aria": "3D 视口",
  "app.title": "AETHER-CAD 工业工作台",
  "unsaved.dot": "未保存的更改（预留，待 G4 接入文档脏状态）",
} as const;

/** Keys owned by the shell (frozen for the duration of Phase 17). */
export type ShellTextKey = keyof typeof ZH;

/** English mirror — a missing key is a compile error. */
const EN: Readonly<Record<ShellTextKey, string>> = {
  "document.untitled": "Untitled.aether",
  "document.unsaved": "Unsaved changes",
  "appbar.info": "Application info",
  "appbar.more": "More",
  "appbar.palette": "Command palette",
  "about.body": "Offline parametric CAD workbench",
  "about.mode": "Mode",
  "about.endpoint": "Kernel endpoint",
  "about.locale": "Language",
  "about.wave": "Product-default build (OCCT) · capabilities are probed live",
  "command.notWired": "Command layer lands with G2",
  "command.notWiredHint": "No command bus is injected yet; commands stay disabled with a reason.",
  "command.failed": "Command failed",
  "label.gear": "Gear",
  "label.thread": "Thread",
  "label.interference": "Interference check",
  "label.dfm": "DFM check",
  "stage.model": "Model",
  "stage.assemble": "Assemble",
  "stage.inspect": "Inspect",
  "stage.deliver": "Deliver",
  "stage.aria": "Work phase",
  "menubar.aria": "Main menu",
  "commandbar.aria": "Command bar",
  "commandbar.stageAria": "Work phase",
  "commandbar.collapse": "Collapse command bar",
  "commandbar.expand": "Expand command bar",
  "statusbar.aria": "Status bar",
  "status.latency": "Latency",
  "status.stepsLabel": "Steps",
  "status.stepsUnit": "steps",
  "status.stepsUnknown": "Steps —",
  "status.unitLabel": "Unit",
  "status.coordinatesLabel": "Coordinates",
  "status.coordinatesUnknown": "Coordinates —",
  "status.selectionLabel": "Selection",
  "status.facesUnit": "faces",
  "status.edgesUnit": "edges",
  "status.selectionTitle": "Face selection comes from the integer selection set; edge selection arrives with the G3 viewport",
  "status.watertightLabel": "Watertight",
  "status.warningsLabel": "Warnings",
  "status.warningsUnknown": "Warnings —",
  "status.messageLabel": "Message",
  "status.noMessage": "—",
  "status.loadingMock": "Loading offline mock data…",
  "status.backendError": "Connection failed",
  "status.mockDetail": "Offline mock data (not kernel results)",
  "status.liveDetail": "Latency —",
  "panel.timelineTitle": "Timeline",
  "panel.timelineShort": "Timeline",
  "panel.timelineEmpty": "No steps to replay yet",
  "panel.timelineEmptyDesc": "Run an evaluation or open a model and every constructive step appears here.",
  "panel.leftEmpty": "No construction history yet",
  "panel.leftEmptyDesc": "Run an evaluation or open a model to see each snapshot; click to review or preview a rollback.",
  "panel.rightEmpty": "Nothing selected",
  "panel.rightEmptyDesc": "Pick a face or edge in the viewport, or select a feature in the tree, to inspect geometry, mass properties and parameters.",
  "panel.filter": "Filter",
  "panel.refresh": "Refresh",
  "panel.filterPending": "Not wired yet: in-panel filtering arrives with feature-tree search (use ⌘K to search commands)",
  "panel.refreshPending": "Not wired yet: re-evaluate with 建模 > 重建 or ⌘K → 重建",
  "panel.collapseLeft": "Collapse design history",
  "panel.expandLeft": "Expand design history",
  "panel.collapseRight": "Collapse inspector",
  "panel.expandRight": "Expand inspector",
  "panel.collapseTimeline": "Collapse timeline",
  "panel.expandTimeline": "Expand timeline",
  "panel.timelineTrack": "Timeline step position",
  "panel.registeredAria": "Registered panels",
  "menu.theme": "Theme",
  "theme.light": "Light",
  "theme.dark": "Dark",
  "theme.system": "System",
  "menu.density": "Density",
  "density.compact": "Compact",
  "density.regular": "Regular",
  "menu.panels": "Panels",
  "menu.panelLeft": "Design history panel",
  "menu.panelRight": "Inspector panel",
  "menu.panelTimeline": "Timeline panel",
  "menu.language": "Language",
  "language.zh": "中文（简体）",
  "language.en": "English",
  "viewport.aria": "3D viewport",
  "app.title": "AETHER-CAD industrial workbench",
  "unsaved.dot": "Unsaved changes (reserved for the G4 document dirty state)",
};

const SHELL_MESSAGES: Readonly<Record<Locale, Readonly<Record<ShellTextKey, string>>>> = {
  "zh-CN": ZH,
  en: EN,
};

/**
 * Resolve one shell message. Falls back to zh-CN then to the key itself so a
 * missing entry can never throw or render `undefined`.
 */
export function shellText(key: ShellTextKey, locale: Locale = "zh-CN"): string {
  return SHELL_MESSAGES[locale]?.[key] ?? SHELL_MESSAGES["zh-CN"][key] ?? key;
}

/** React hook: translator bound to the active i18n locale (re-renders on switch). */
export function useShellText(): (key: ShellTextKey) => string {
  const locale = useLocale();
  return useCallback((key: ShellTextKey) => shellText(key, locale), [locale]);
}
