/**
 * AETHER-CAD · WP-G4 · Kernel error-text diagnostic extraction
 * ============================================================================
 * HONESTY NOTE — read before extending this file.
 *
 * `POST /api/evaluate` failures arrive as a single free-text string in
 * `cadStore.lastError`; the backend does **not** yet return structured
 * diagnostics (03 §4.6, gap B2: no `source_span` / `feature_name` / `code` per
 * error). The only machine-usable location information is therefore the text
 * itself, usually `Syntax error at L:C` or `line L:C`.
 *
 * This module extracts exactly that: a best-effort 1-based line/column from the
 * kernel's own wording. It is deliberately conservative:
 *  - only recognised patterns produce a marker (no guessing from arbitrary
 *    numbers in other errors),
 *  - the raw message is always preserved and shown verbatim in the tooltip,
 *  - the UI labels the source as "错误位置来自内核报错文本".
 *
 * When the backend gains structured diagnostics, replace this parser with the
 * contract data and keep the same `KernelDiagnostic` shape so the UI does not
 * change twice (03 §4.6 P1).
 */

/** Where the line/column came from (kept for tests + honest UI copy). */
export type DiagnosticPattern =
  | "syntax-error-at"
  | "line-column"
  | "line-col-l"
  | "line-only"
  | "keyword-line-column";

/** Best-effort diagnostic location parsed from kernel error text. */
export interface KernelDiagnostic {
  /** 1-based line claimed by the kernel text (may exceed the document). */
  readonly line: number;
  /** 1-based column, when the text carries one. */
  readonly column: number | null;
  /** Raw kernel message, unmodified. */
  readonly message: string;
  readonly pattern: DiagnosticPattern;
}

const PATTERNS: ReadonlyArray<{ pattern: DiagnosticPattern; regex: RegExp }> = [
  // `Syntax error at 12:5: ...` (the format the plan quotes).
  { pattern: "syntax-error-at", regex: /Syntax\s+error\s+at\s+(\d+)\s*[:：]\s*(\d+)/i },
  // `line 12, column 5` / `line 12 column 5`.
  { pattern: "line-column", regex: /\bline\s+(\d+)\D{0,8}column\s+(\d+)/i },
  // `L12:5` (compact form used by the command line).
  { pattern: "line-col-l", regex: /\bL(\d+)\s*[:：]\s*(\d+)\b/ },
  // `line 12:5` / `line 12, 5`.
  { pattern: "line-only", regex: /\bline\s+(\d+)\s*(?:[:：,]\s*(\d+))?/i },
  // `error at 12:5` for any other error wording (parse/expected/…).
  {
    pattern: "keyword-line-column",
    regex:
      /\b(?:error|parse|syntax|expected|unexpected|invalid)\b[^\d\n]{0,60}?(\d+)\s*[:：]\s*(\d+)/i,
  },
];

function toPositiveInteger(raw: string | undefined): number | null {
  if (raw === undefined) return null;
  const value = Number.parseInt(raw, 10);
  return Number.isFinite(value) && value > 0 ? value : null;
}

/**
 * Parse a kernel error string into a best-effort location. Returns `null` when
 * the text does not match any recognised location format — callers then show
 * the message without a gutter marker (never a fake location).
 */
export function parseKernelDiagnostic(
  message: string | null | undefined
): KernelDiagnostic | null {
  if (typeof message !== "string" || message.trim().length === 0) return null;
  for (const { pattern, regex } of PATTERNS) {
    const match = regex.exec(message);
    if (!match) continue;
    const line = toPositiveInteger(match[1]);
    const column = toPositiveInteger(match[2]);
    if (line === null) continue;
    return { line, column, message, pattern };
  }
  return null;
}

/**
 * Clamp the claimed line to the document for gutter placement. The raw
 * diagnostic keeps the kernel's number, so the tooltip never lies if the kernel
 * reports a line past the end of the editor buffer.
 */
export function resolveDiagnosticLine(
  diagnostic: KernelDiagnostic | null,
  lineCount: number
): number | null {
  if (!diagnostic || !Number.isFinite(lineCount) || lineCount <= 0) return null;
  return Math.min(Math.max(1, diagnostic.line), lineCount);
}

/** Line numbers that a diagnostic points at (0 or 1 entries), for the gutter. */
export function diagnosticLines(
  diagnostic: KernelDiagnostic | null,
  lineCount: number
): number[] {
  const line = resolveDiagnosticLine(diagnostic, lineCount);
  return line === null ? [] : [line];
}
