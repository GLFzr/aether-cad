/**
 * AETHER-CAD · WP-G4 · Code-editor copy (zh-CN)
 * ---------------------------------------------------------------------------
 * Shared words come from the G0 dictionary (`useT`). G4-specific strings live
 * here because `i18n/*.ts` is outside this work package's write scope; the
 * REPORT lists the `editor.*` keys the Lead must merge.
 */

/** G4 code-editor strings. */
export const EDITOR_COPY = {
  title: "AetherScript",
  workspaceLabel: "源码编辑器",
  titleHint: "构造快照链背后的文本本体：每次求值由内核解析整份源码",
  revaluate: "重新求值",
  revaluateHint: "重新求值（Ctrl/⌘+Enter）：调用内核 /api/evaluate；离线 mock 模式重建本地快照",
  pendingSync: "等待内核确认…",
  synced: "已同步",
  errorSource: "错误位置来自内核报错文本（唯一诊断来源）",
  errorAt: (line: number, column: number | null) =>
    column === null ? `内核报错定位：L${line}` : `内核报错定位：L${line}:${column}`,
  noLocation: "内核报错未给出可解析的行号，仅显示原文",
  clearError: "清除错误",
  lineColumn: (line: number, column: number) => `行 ${line}，列 ${column}`,
  lineCount: (lines: number) => `${lines} 行`,
  stepCount: (steps: number) => `${steps} 步快照`,
  tabHint: "Tab 缩进 2 空格",
  revaluateShortcut: "⌘/Ctrl+Enter",
  highlightHint: (line: number) => `已定位到 L${line}（1.5s 高亮）`,
  linkedToTree: "光标 L{line} → 特征树高亮",
  bracketHint: "括号不配对仅由内核报错揭示（无前端解析器）",
  pendingBarLabel: "正在等待内核重算（pending backend sync）",
  legend: "词法着色",
  emptyTitle: "源码为空",
  emptyDescription: "在上方输入 AetherScript，或载入示例数据。",
  readOnlyPending: "只读：本编辑器不做本地语法校验，求值以内核为准。",
  gutterLabel: "行号",
  tokenCount: (n: number) => `${n} tokens`,
} as const;
