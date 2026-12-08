/**
 * AETHER-CAD · WP-G4 · Code-editor barrel
 * ============================================================================
 * Panel + slot-ready wrapper + the frozen `spanLink` API. `spanLink` is
 * re-exported here (the API is frozen in `./spanLink.ts`) so the Lead/viewport
 * can subscribe without importing the file directly.
 */
export { CodeEditorPanel } from "./CodeEditorPanel";
export type { CodeEditorPanelProps } from "./CodeEditorPanel";
export { CodeEditorSlotPanel } from "./CodeEditorSlotPanel";
export { useEditorState, EDITOR_LINE_HEIGHT, TAB_INDENT } from "./useEditorState";
export type { EditorState, FocusedSpan } from "./useEditorState";
export { EditorGutter } from "./EditorGutter";
export type { EditorGutterProps } from "./EditorGutter";
export {
  FOCUS_HIGHLIGHT_MS,
  clearSpanFocus,
  focusSpan,
  getCursorLine,
  getSpanFocus,
  publishCursorLine,
  subscribeCursorLine,
  subscribeSpanFocus,
} from "./spanLink";
export type { SpanFocusRequest, SpanLinkSpan } from "./spanLink";
export {
  DSL_ANNOTATIONS,
  DSL_KEYWORDS,
  DSL_OPERATOR_ALIASES,
  DSL_OPERATORS,
  DSL_UNITS,
  SELECTOR_FUNCTIONS,
  SELECTOR_PREDICATES,
  TOKEN_CLASSES,
  TOKEN_LEGEND,
  tokenize,
  tokenizeLines,
} from "./syntax";
export type { Token, TokenLine, TokenType } from "./syntax";
export { parseKernelDiagnostic, resolveDiagnosticLine } from "./diagnostics";
export type { DiagnosticPattern, KernelDiagnostic } from "./diagnostics";
export { EDITOR_COPY } from "./labels";
