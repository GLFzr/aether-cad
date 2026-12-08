/**
 * AETHER-CAD · diagnostics centre messages (WP-G6, feature-local i18n)
 *
 * G0 froze `src/i18n/**`; these keys live with the WP-G6 panels until the Lead
 * merges them into the global table (see WP-G6 REPORT §⑪). The four state LABELS
 * are NOT duplicated here: they come from G0's `status.*` i18n keys via
 * `STATUS_LABEL_KEYS` (design/contracts.ts), which is the frozen vocabulary.
 */
import { createFeatureMessages } from "../../lib/featureMessages";

const zh = {
  "diagnostics.title": "诊断中心",
  "diagnostics.legend.title": "诚实性图例",
  "diagnostics.legend.live": "实测可用：数据来自真实响应，可直接使用。",
  "diagnostics.legend.degraded": "已降级：能用，但带有后端声明的回退/限制，必须显示原因。",
  "diagnostics.legend.refused": "已拒绝：明确不支持并给出原因；不是崩溃，也不是假成功。",
  "diagnostics.legend.library-only": "仅库级：有实现与测试，但产品 HTTP / MCP 不可达，不得当作可用。",
  "diagnostics.legend.absent": "未实现：代码层不存在，不得用 refused / unknown 冒充。",
  "diagnostics.legend.unknown": "未结算：超时/网络失败/未接线；灰色，禁止当成绿色。",

  "diagnostics.source.api": "API",
  "diagnostics.source.mcp": "MCP",
  "diagnostics.source.export": "导出",
  "diagnostics.source.import": "导入",
  "diagnostics.source.capabilities": "能力",
  "diagnostics.source.store": "工作区",
  "diagnostics.source.feature": "界面",

  "diagnostics.kind.receipt": "回执",
  "diagnostics.kind.state": "状态",

  "diagnostics.column.time": "时间",
  "diagnostics.column.source": "来源",
  "diagnostics.column.status": "状态",
  "diagnostics.column.summary": "摘要",
  "diagnostics.entries": "{count} 条记录",
  "diagnostics.clear": "清空",
  "diagnostics.empty.title": "还没有诊断记录",
  "diagnostics.empty.description": "导出、导入、MCP 调用或工作区失败会出现在这里；不在本地伪造记录。",

  "diagnostics.expand": "展开详情",
  "diagnostics.collapse": "收起详情",
  "diagnostics.detail.title": "详情",
  "diagnostics.detail.raw": "原始 payload（截断）",
  "diagnostics.detail.truncated": "已截断：仅显示前 {count} 字符",
  "diagnostics.copy": "复制",
  "diagnostics.copied": "已复制",
  "diagnostics.copyFailed": "复制失败（剪贴板不可用）",
  "diagnostics.retry": "重试",
  "diagnostics.retryTriggered": "已触发重试",
  "diagnostics.storeLastError": "工作区最后错误",

  "diagnostics.toast.newRefused": "新的「不支持」记录",
  "diagnostics.toast.newDegraded": "新的降级记录",
  "diagnostics.toast.newError": "新的错误记录",
  "diagnostics.toast.newReceipt": "新的交付回执",
  "diagnostics.toast.newInfo": "新的诊断记录",
} as const;

const en: Record<keyof typeof zh, string> = {
  "diagnostics.title": "Diagnostics",
  "diagnostics.legend.title": "Honesty legend",
  "diagnostics.legend.live": "Measured available: the data came from a real response and can be used.",
  "diagnostics.legend.degraded":
    "Degraded: usable, with a backend-declared fallback/limit; the reason must be shown.",
  "diagnostics.legend.refused":
    "Refused: explicitly unsupported with a reason; not a crash, not a fake success.",
  "diagnostics.legend.library-only":
    "Library-only: implemented and tested in a crate but unreachable from the product HTTP / MCP surface; never count it as available.",
  "diagnostics.legend.absent":
    "Not implemented: no code exists; never disguise it as refused / unknown.",
  "diagnostics.legend.unknown":
    "Not settled: timeout / network failure / not wired; grey, never green.",

  "diagnostics.source.api": "API",
  "diagnostics.source.mcp": "MCP",
  "diagnostics.source.export": "Export",
  "diagnostics.source.import": "Import",
  "diagnostics.source.capabilities": "Capabilities",
  "diagnostics.source.store": "Workspace",
  "diagnostics.source.feature": "UI",

  "diagnostics.kind.receipt": "receipt",
  "diagnostics.kind.state": "state",

  "diagnostics.column.time": "Time",
  "diagnostics.column.source": "Source",
  "diagnostics.column.status": "Status",
  "diagnostics.column.summary": "Summary",
  "diagnostics.entries": "{count} entries",
  "diagnostics.clear": "Clear",
  "diagnostics.empty.title": "No diagnostics yet",
  "diagnostics.empty.description":
    "Exports, imports, MCP calls and workspace failures appear here; nothing is fabricated locally.",

  "diagnostics.expand": "Expand details",
  "diagnostics.collapse": "Collapse details",
  "diagnostics.detail.title": "Details",
  "diagnostics.detail.raw": "Raw payload (truncated)",
  "diagnostics.detail.truncated": "Truncated: only the first {count} characters are shown",
  "diagnostics.copy": "Copy",
  "diagnostics.copied": "Copied",
  "diagnostics.copyFailed": "Copy failed (clipboard unavailable)",
  "diagnostics.retry": "Retry",
  "diagnostics.retryTriggered": "Retry triggered",
  "diagnostics.storeLastError": "Last workspace error",

  "diagnostics.toast.newRefused": "New 'unsupported' entry",
  "diagnostics.toast.newDegraded": "New degraded entry",
  "diagnostics.toast.newError": "New error entry",
  "diagnostics.toast.newReceipt": "New delivery receipt",
  "diagnostics.toast.newInfo": "New diagnostic entry",
};

export const { useMessages: useDiagnosticMessages, messageFor: diagnosticMessageFor } =
  createFeatureMessages(zh, en);

/** Message keys of the diagnostics centre. */
export type DiagnosticsMessageKey = keyof typeof zh;
