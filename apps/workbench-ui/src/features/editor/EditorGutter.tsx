/**
 * AETHER-CAD · WP-G4 · EditorGutter
 * ============================================================================
 * Line numbers, the current-line marker and the kernel-error marker.
 *
 * The gutter never guesses: a red dot appears only when the kernel error text
 * was parsed into a line (see `diagnostics.ts`); its tooltip shows the raw
 * message so the user can judge the extraction themselves.
 *
 * The list is rendered inside a translated container instead of its own scroll
 * box, so it stays pixel-aligned with the textarea without any layout
 * measurement (works in jsdom and in real browsers).
 */
import { cn } from "../../components/primitives";
import { EDITOR_COPY } from "./labels";
import { EDITOR_LINE_HEIGHT } from "./useEditorState";

/** Props for {@link EditorGutter}. */
export interface EditorGutterProps {
  readonly lineCount: number;
  readonly activeLine: number;
  readonly diagnosticLine: number | null;
  readonly diagnosticMessage?: string | null;
  readonly focusedSpan: { startLine: number; endLine: number } | null;
  readonly scrollTop: number;
}

/** Non-interactive gutter column (the textarea remains the single focus target). */
export function EditorGutter({
  lineCount,
  activeLine,
  diagnosticLine,
  diagnosticMessage,
  focusedSpan,
  scrollTop,
}: EditorGutterProps) {
  return (
    <div
      data-testid="editor-gutter"
      aria-label={EDITOR_COPY.gutterLabel}
      className="relative w-9 shrink-0 overflow-hidden border-r border-separator bg-surface-2/40"
      style={{ height: "100%" }}
    >
      <div
        style={{ transform: `translateY(-${scrollTop}px)` }}
        className="select-none font-mono text-caption2 tabular-nums text-ink-4"
      >
        {Array.from({ length: Math.max(1, lineCount) }, (_, index) => {
          const line = index + 1;
          const isActive = line === activeLine;
          const hasDiagnostic = line === diagnosticLine;
          const isFocused =
            focusedSpan !== null && line >= focusedSpan.startLine && line <= focusedSpan.endLine;
          return (
            <div
              key={line}
              data-line-number={line}
              data-active-line={isActive || undefined}
              data-diagnostic-line={hasDiagnostic || undefined}
              style={{ height: EDITOR_LINE_HEIGHT }}
              className={cn(
                "relative flex items-center justify-end gap-0.5 pr-1.5",
                isActive && "text-ink bg-fill-hover",
                isFocused && "bg-selection-tint",
                hasDiagnostic && "text-status-red"
              )}
            >
              {hasDiagnostic ? (
                <span
                  data-testid="editor-diagnostic-dot"
                  aria-label={EDITOR_COPY.errorSource}
                  title={diagnosticMessage ?? EDITOR_COPY.errorSource}
                  className="h-1.5 w-1.5 shrink-0 rounded-full bg-status-red"
                />
              ) : null}
              {isFocused ? (
                <span
                  aria-hidden="true"
                  className="absolute inset-y-0 left-0 w-0.5 rounded-full bg-accent"
                />
              ) : null}
              <span>{line}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
