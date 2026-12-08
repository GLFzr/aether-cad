/**
 * AETHER-CAD · WP-G4 · CodeEditorPanel
 * ============================================================================
 * Dependency-free AetherScript editor: a native `<textarea>` (input, selection,
 * IME, undo) layered over a `<pre>` highlight overlay, a line gutter, a
 * current-line marker and kernel-text diagnostics.
 *
 * Why not Monaco/CodeMirror: the offline pnpm store cannot resolve new packages
 * (plan C2) and the deliverable is a single embedded chunk (C8); the DSL is
 * small enough that a hand-written tokenizer is both cheaper and honest about
 * what it validates (nothing — the kernel is the parser).
 *
 * The textarea is the controlled source of truth (`cadStore.sourceCode`), so
 * parameter sliders and commands reflect immediately; no second buffer exists.
 */
import { AlertTriangle, Braces, RefreshCw } from "lucide-react";

import {
  Button,
  Kbd,
  Panel,
  cn,
} from "../../components/primitives";
import { useT } from "../../i18n";
import { TREE_COPY } from "../tree/labels";
import { EDITOR_COPY } from "./labels";
import { EditorGutter } from "./EditorGutter";
import { TOKEN_CLASSES } from "./syntax";
import { useEditorState, EDITOR_LINE_HEIGHT } from "./useEditorState";

/** Props for {@link CodeEditorPanel}. */
export interface CodeEditorPanelProps {
  readonly className?: string;
  /** Render inside G0 `Panel` chrome (default) or bare. */
  readonly chrome?: boolean;
}

/** AetherScript source editor (centre/left panel). */
export function CodeEditorPanel({ className, chrome = true }: CodeEditorPanelProps) {
  const t = useT();
  const editor = useEditorState();
  const {
    lines,
    tokenLines,
    activeLine,
    activeColumn,
    diagnostic,
    diagnosticLine,
    focusedSpan,
    pendingBackendSync,
    lastError,
    stepCount,
    ownerStepIndex,
    ownerStepLine,
  } = editor;

  const body = (
    <div className="flex h-full min-h-0 flex-col">
      {/* Backend sync progress: `pendingBackendSync` finally has a consumer (UX-6). */}
      <div
        data-testid="editor-pending-bar"
        role="progressbar"
        aria-label={EDITOR_COPY.pendingBarLabel}
        aria-hidden={pendingBackendSync ? undefined : true}
        className={cn(
          "h-0.5 shrink-0 overflow-hidden bg-separator",
          pendingBackendSync ? "visible" : "invisible"
        )}
      >
        <div
          className={cn(
            "h-full w-1/3 rounded-full bg-accent",
            pendingBackendSync && "animate-pulse"
          )}
        />
      </div>

      {lastError ? (
        <div
          data-testid="editor-error-banner"
          role="alert"
          className="flex shrink-0 flex-col gap-0.5 border-b border-separator bg-status-red/10 px-2 py-1"
        >
          <div className="flex items-start gap-1.5">
            <AlertTriangle
              className="mt-0.5 h-3.5 w-3.5 shrink-0 text-status-red"
              aria-hidden="true"
            />
            <span
              data-testid="editor-error-message"
              title={lastError}
              className="min-w-0 flex-1 whitespace-pre-wrap break-words font-mono text-caption2 text-status-red"
            >
              {lastError}
            </span>
            <Button size="sm" variant="ghost" onClick={editor.clearError} title={EDITOR_COPY.clearError}>
              {t("common.close")}
            </Button>
          </div>
          <div className="flex flex-wrap items-center gap-1.5 pl-5 text-caption2 text-ink-3">
            <span>{EDITOR_COPY.errorSource}</span>
            <span aria-hidden="true">·</span>
            {diagnostic ? (
              <span data-testid="editor-error-location">
                {EDITOR_COPY.errorAt(diagnostic.line, diagnostic.column)}
              </span>
            ) : (
              <span data-testid="editor-error-no-location">{EDITOR_COPY.noLocation}</span>
            )}
          </div>
        </div>
      ) : null}

      <div className="relative flex min-h-0 flex-1 overflow-hidden">
        <EditorGutter
          lineCount={lines.length}
          activeLine={activeLine}
          diagnosticLine={diagnosticLine}
          diagnosticMessage={diagnostic?.message ?? null}
          focusedSpan={focusedSpan}
          scrollTop={editor.scrollTop}
        />

        <div className="relative min-h-0 min-w-0 flex-1">
          {/* Highlight overlay: pointer-events none; scroll is driven by the textarea. */}
          <pre
            ref={editor.preRef}
            data-testid="editor-highlight"
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 m-0 overflow-hidden whitespace-pre p-2 font-mono text-body leading-5"
            style={{ tabSize: 2 }}
          >
            {tokenLines.map((tokenLine) => {
              const isActive = tokenLine.line === activeLine;
              const isFocused =
                focusedSpan !== null &&
                tokenLine.line >= focusedSpan.startLine &&
                tokenLine.line <= focusedSpan.endLine;
              const hasDiagnostic = tokenLine.line === diagnosticLine;
              return (
                <div
                  key={tokenLine.line}
                  data-editor-line={tokenLine.line}
                  data-highlighted={isFocused || undefined}
                  data-active-line={isActive || undefined}
                  data-diagnostic-line={hasDiagnostic || undefined}
                  style={{ height: EDITOR_LINE_HEIGHT }}
                  className={cn(
                    "min-w-max",
                    isActive && "bg-fill-hover",
                    isFocused && "bg-selection-tint",
                    hasDiagnostic &&
                      "underline decoration-status-red/70 decoration-wavy decoration-2 underline-offset-2"
                  )}
                >
                  {tokenLine.tokens.length === 0 ? (
                    "\u00A0"
                  ) : (
                    tokenLine.tokens.map((token, index) => (
                      <span
                        key={`${token.start}-${index}`}
                        data-token-type={token.type}
                        className={TOKEN_CLASSES[token.type]}
                      >
                        {token.value}
                      </span>
                    ))
                  )}
                </div>
              );
            })}
          </pre>

          {/* Real input: transparent text, visible caret; native selection/IME/undo. */}
          <textarea
            ref={editor.textareaRef}
            data-testid="editor-textarea"
            aria-label={EDITOR_COPY.workspaceLabel}
            aria-describedby="editor-footer-hint"
            value={editor.sourceCode}
            wrap="off"
            spellCheck={false}
            autoCapitalize="off"
            autoCorrect="off"
            onChange={(event) => editor.handleChange(event.target.value)}
            onKeyDown={editor.handleKeyDown}
            onSelect={editor.handleSelect}
            onKeyUp={editor.handleSelect}
            onClick={editor.handleSelect}
            onFocus={editor.handleSelect}
            onScroll={editor.handleScroll}
            className="absolute inset-0 h-full w-full resize-none overflow-auto whitespace-pre bg-transparent p-2 font-mono text-body leading-5 text-transparent caret-ink outline-none selection:bg-selection-tint"
            style={{ tabSize: 2 }}
          />
        </div>
      </div>

      <footer
        id="editor-footer-hint"
        className="flex h-6 shrink-0 items-center gap-2 overflow-hidden border-t border-separator px-2 text-caption2 text-ink-3"
      >
        <span data-testid="editor-position" className="shrink-0 font-mono tabular-nums">
          {EDITOR_COPY.lineColumn(activeLine, activeColumn)}
        </span>
        <span aria-hidden="true">·</span>
        <span className="shrink-0 font-mono tabular-nums">{EDITOR_COPY.lineCount(lines.length)}</span>
        <span aria-hidden="true">·</span>
        <span className="shrink-0 font-mono tabular-nums">{EDITOR_COPY.stepCount(stepCount)}</span>
        {ownerStepIndex !== null && ownerStepLine ? (
          <>
            <span aria-hidden="true">·</span>
            <span data-testid="editor-owner-step" className="shrink-0 truncate">
              {TREE_COPY.stepMeta(`L${ownerStepLine.startLine}`, `步 ${ownerStepIndex + 1}`)}
            </span>
          </>
        ) : null}
        <span className="min-w-0 flex-1" />
        <span className="shrink-0">{EDITOR_COPY.tabHint}</span>
        <span aria-hidden="true">·</span>
        <span className="shrink-0">{EDITOR_COPY.revaluateShortcut}</span>
        <Kbd keys={["⌘", "↵"]} className="shrink-0" />
      </footer>
    </div>
  );

  if (!chrome) {
    return (
      <div data-testid="code-editor-panel" className={cn("h-full min-h-0", className)}>
        {body}
      </div>
    );
  }

  return (
    <div data-testid="code-editor-panel" className={cn("h-full min-h-0", className)}>
      <Panel
        title={EDITOR_COPY.title}
        icon={Braces}
        padded={false}
        bodyClassName="!overflow-hidden"
        className="h-full"
        actions={
          <>
            <span
              data-testid="editor-sync-state"
              className={cn(
                "font-mono text-caption2",
                pendingBackendSync ? "text-status-orange" : "text-ink-3"
              )}
              title={pendingBackendSync ? EDITOR_COPY.pendingSync : EDITOR_COPY.synced}
            >
              {pendingBackendSync ? EDITOR_COPY.pendingSync : EDITOR_COPY.synced}
            </span>
            <Button
              size="sm"
              variant="ghost"
              icon={RefreshCw}
              onClick={editor.revaluate}
              title={`${EDITOR_COPY.revaluateHint}（${EDITOR_COPY.revaluateShortcut}）`}
              data-testid="editor-revaluate"
            >
              {EDITOR_COPY.revaluate}
            </Button>
          </>
        }
      >
        {body}
      </Panel>
    </div>
  );
}
