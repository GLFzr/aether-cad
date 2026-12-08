/**
 * AETHER-CAD · WP-G4 · `spanLink` — frozen cross-component linkage API
 * ============================================================================
 * The product's thesis is "constructive snapshot chain + textual DSL", so the
 * two views must be linked: clicking a tree row focuses the matching source
 * span, and moving the editor caret highlights the owning tree row.
 *
 * This module is deliberately framework-free (no React import, no store) so it
 * is the single seam between:
 *
 *   tree row click ──focusSpan(span)──▶ editor scrolls + highlights 1.5 s
 *   editor caret   ──publishCursorLine(line)──▶ tree highlights owner row
 *   Lead / viewport ──subscribeSpanFocus(...)──▶ viewport can highlight step
 *
 * FROZEN API (do not rename without updating the WP-G4 REPORT + consumers):
 *
 *   interface SpanLinkSpan { startLine; endLine?; startCol?; endCol?;
 *                            startByte?; endByte? }
 *   interface SpanFocusRequest { span: SpanLinkSpan; nonce: number }
 *   focusSpan(span: SpanLinkSpan): void
 *   subscribeSpanFocus(listener: (request: SpanFocusRequest) => void): () => void
 *   getSpanFocus(): SpanFocusRequest | null
 *   clearSpanFocus(): void
 *   publishCursorLine(line: number | null): void
 *   subscribeCursorLine(listener: (line: number | null) => void): () => void
 *   getCursorLine(): number | null
 *   FOCUS_HIGHLIGHT_MS = 1500
 *
 * Every listener is isolated: a throwing subscriber must not prevent the other
 * subscribers (editor, tree, viewport) from reacting.
 */

/** A source range in 1-based line numbers; byte/col fields are optional. */
export interface SpanLinkSpan {
  readonly startLine: number;
  readonly endLine?: number;
  readonly startCol?: number;
  readonly endCol?: number;
  readonly startByte?: number;
  readonly endByte?: number;
}

/** One focus request. `nonce` changes on every call, even for the same span. */
export interface SpanFocusRequest {
  readonly span: SpanLinkSpan;
  readonly nonce: number;
}

/** How long a transient focus highlight stays visible (03 §4.5: 1.5 s). */
export const FOCUS_HIGHLIGHT_MS = 1500;

type FocusListener = (request: SpanFocusRequest) => void;
type CursorListener = (line: number | null) => void;

const focusListeners = new Set<FocusListener>();
const cursorListeners = new Set<CursorListener>();

let currentFocus: SpanFocusRequest | null = null;
let currentCursorLine: number | null = null;
let nonce = 0;

function notifyFocus(request: SpanFocusRequest): void {
  for (const listener of focusListeners) {
    try {
      listener(request);
    } catch (error) {
      // A broken consumer must not stop the other linked views.
      if (import.meta.env.DEV) {
        console.warn("[spanLink] focus listener failed", error);
      }
    }
  }
}

function notifyCursor(line: number | null): void {
  for (const listener of cursorListeners) {
    try {
      listener(line);
    } catch (error) {
      if (import.meta.env.DEV) {
        console.warn("[spanLink] cursor listener failed", error);
      }
    }
  }
}

/** Normalize a caller span: clamp lines to ≥1, order start/end, keep byte data. */
function normalizeSpan(span: SpanLinkSpan): SpanLinkSpan {
  const startLine = Number.isFinite(span.startLine) ? Math.max(1, Math.trunc(span.startLine)) : 1;
  const rawEnd = Number.isFinite(span.endLine ?? NaN) ? Math.trunc(span.endLine as number) : startLine;
  const endLine = Math.max(startLine, rawEnd);
  return {
    startLine,
    endLine,
    ...(span.startCol !== undefined ? { startCol: span.startCol } : {}),
    ...(span.endCol !== undefined ? { endCol: span.endCol } : {}),
    ...(span.startByte !== undefined ? { startByte: span.startByte } : {}),
    ...(span.endByte !== undefined ? { endByte: span.endByte } : {}),
  };
}

/**
 * Ask every linked view to focus a source span (tree → editor, Lead → viewport).
 * Late subscribers do not receive past requests; call {@link getSpanFocus} to
 * seed initial state if needed.
 */
export function focusSpan(span: SpanLinkSpan): void {
  nonce += 1;
  currentFocus = { span: normalizeSpan(span), nonce };
  notifyFocus(currentFocus);
}

/** Last focus request (used by tests and late subscribers). */
export function getSpanFocus(): SpanFocusRequest | null {
  return currentFocus;
}

/** Drop the current focus request without emitting a synthetic "clear" event. */
export function clearSpanFocus(): void {
  currentFocus = null;
}

/** Subscribe to span focus requests. Returns the unsubscribe function. */
export function subscribeSpanFocus(listener: FocusListener): () => void {
  focusListeners.add(listener);
  return () => {
    focusListeners.delete(listener);
  };
}

/**
 * Publish the editor's caret line (1-based) so the tree can highlight the
 * owning step. `null` means "no caret / editor blurred".
 */
export function publishCursorLine(line: number | null): void {
  const normalized =
    line === null || !Number.isFinite(line) ? null : Math.max(1, Math.trunc(line));
  if (normalized === currentCursorLine) return;
  currentCursorLine = normalized;
  notifyCursor(normalized);
}

/** Current published caret line (1-based), or `null`. */
export function getCursorLine(): number | null {
  return currentCursorLine;
}

/** Subscribe to caret-line changes. Returns the unsubscribe function. */
export function subscribeCursorLine(listener: CursorListener): () => void {
  cursorListeners.add(listener);
  return () => {
    cursorListeners.delete(listener);
  };
}

/**
 * Reset every module-level channel. Test-only helper (exported for the G4 test
 * suite); production code never calls it.
 */
export function resetSpanLinkForTests(): void {
  focusListeners.clear();
  cursorListeners.clear();
  currentFocus = null;
  currentCursorLine = null;
  nonce = 0;
}
