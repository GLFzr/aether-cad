/**
 * AETHER-CAD · diagnostics feature barrel (WP-G6)
 *
 * Integration (WP-G7/G1): mount `<DiagnosticsPanel />` as the body of the
 * bottom/right "诊断中心" panel. It requires the shell's G0 `ToastProvider`
 * (new entries are announced through `useToast`). No props are required.
 *
 * Any panel that wants its refusals/receipts in this centre imports
 * `recordDiagnostic` from here; plain API/MCP failures are captured
 * automatically by `api/errors.ts` once this module is loaded.
 */
export { DiagnosticsPanel, useDiagnosticsCount } from "./DiagnosticsPanel";
export type { DiagnosticsPanelProps } from "./DiagnosticsPanel";
export {
  clearDiagnostics,
  diagnosticFromAetherError,
  MAX_DIAGNOSTIC_ENTRIES,
  recordAetherErrorAs,
  recordDiagnostic,
  useDiagnosticsStore,
} from "./diagnosticsStore";
export type {
  DiagnosticEntry,
  DiagnosticEntryInput,
  DiagnosticEntryKind,
  DiagnosticSeverity,
  DiagnosticSource,
  DiagnosticsState,
} from "./diagnosticsStore";
export type { DiagnosticsMessageKey } from "./messages";
