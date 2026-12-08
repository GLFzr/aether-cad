/**
 * AETHER-CAD · WP-G4 · `useEditorState`
 * ============================================================================
 * State + behaviour for {@link CodeEditorPanel}. The document is **owned by the
 * store** (`cadStore.sourceCode`): this hook keeps no second copy, so external
 * writes — parameter sliders via `updateParameterValue`, commands via
 * `setSourceCode`, the mock provider on boot — appear in the editor immediately.
 *
 * Responsibilities:
 *  - line/column caret tracking → `spanLink.publishCursorLine` (tree reverse link),
 *  - tree → editor focus: `spanLink.subscribeSpanFocus` → scroll + 1.5 s highlight,
 *  - kernel-text diagnostics (see `diagnostics.ts` for the honesty limits),
 *  - Tab / Shift+Tab indentation and ⌘/Ctrl+Enter re-evaluation.
 */
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type RefObject,
} from "react";

import { useCadStore } from "../../store/cadStore";
import { stepIndexForLine } from "../tree/model";
import {
  parseKernelDiagnostic,
  resolveDiagnosticLine,
  type KernelDiagnostic,
} from "./diagnostics";
import {
  FOCUS_HIGHLIGHT_MS,
  publishCursorLine,
  subscribeSpanFocus,
} from "./spanLink";
import { tokenize, tokenizeLines, type Token, type TokenLine } from "./syntax";

/** Fixed line box used by the gutter/overlay/textarea (font-mono 13px / 20px). */
export const EDITOR_LINE_HEIGHT = 20;

/** Indentation inserted by Tab (AetherScript examples use 4 spaces; 2 is the UI default). */
export const TAB_INDENT = "  ";

/** A text edit that also repositions the caret (used by Tab/Shift+Tab). */
export interface TextEditResult {
  readonly text: string;
  readonly caret: number;
}

/** Insert `indent` at the caret (or indent every selected line). */
export function insertIndent(
  text: string,
  selectionStart: number,
  selectionEnd: number,
  indent: string = TAB_INDENT
): TextEditResult {
  const start = Math.min(text.length, Math.max(0, selectionStart));
  const end = Math.min(text.length, Math.max(start, selectionEnd));
  if (start === end) {
    return { text: text.slice(0, start) + indent + text.slice(start), caret: start + indent.length };
  }
  const lineStart = text.lastIndexOf("\n", start - 1) + 1;
  const segment = text.slice(lineStart, end);
  const indented = segment
    .split("\n")
    .map((line) => indent + line)
    .join("\n");
  return {
    text: text.slice(0, lineStart) + indented + text.slice(end),
    caret: start + indent.length,
  };
}

/** Remove one indent level from the line holding the caret (Shift+Tab). */
export function outdent(
  text: string,
  selectionStart: number,
  selectionEnd: number,
  indent: string = TAB_INDENT
): TextEditResult {
  const start = Math.min(text.length, Math.max(0, selectionStart));
  const end = Math.min(text.length, Math.max(start, selectionEnd));
  const lineStart = text.lastIndexOf("\n", start - 1) + 1;
  const lineEnd = text.indexOf("\n", lineStart);
  const stop = lineEnd === -1 ? text.length : lineEnd;
  const line = text.slice(lineStart, stop);
  if (!line.startsWith(indent)) return { text, caret: start };
  const removed = Math.min(indent.length, start - lineStart);
  const nextCaret = start - Math.max(0, removed);
  void end;
  return { text: text.slice(0, lineStart) + line.slice(indent.length) + text.slice(stop), caret: nextCaret };
}

/** 1-based line for a byte offset (clamped to the text). */
export function lineAtOffset(text: string, offset: number): number {
  const clamped = Math.min(text.length, Math.max(0, Math.trunc(offset)));
  let line = 1;
  for (let index = 0; index < clamped; index += 1) {
    if (text[index] === "\n") line += 1;
  }
  return line;
}

/** 1-based column for a byte offset. */
export function columnAtOffset(text: string, offset: number): number {
  const clamped = Math.min(text.length, Math.max(0, Math.trunc(offset)));
  const lineStart = text.lastIndexOf("\n", clamped - 1) + 1;
  return clamped - lineStart + 1;
}

/** Focused source range requested by the tree (1.5 s highlight). */
export interface FocusedSpan {
  readonly startLine: number;
  readonly endLine: number;
  readonly nonce: number;
}

/** Return contract of {@link useEditorState}. */
export interface EditorState {
  readonly sourceCode: string;
  readonly lines: string[];
  readonly tokenLines: TokenLine[];
  readonly tokens: Token[];
  readonly tokenCount: number;
  readonly activeLine: number;
  readonly activeColumn: number;
  readonly diagnostic: KernelDiagnostic | null;
  /** Clamped 1-based line for gutter placement (`null` when unparsable). */
  readonly diagnosticLine: number | null;
  readonly focusedSpan: FocusedSpan | null;
  readonly pendingBackendSync: boolean;
  readonly lastError: string | null;
  readonly stepCount: number;
  readonly ownerStepIndex: number | null;
  readonly ownerStepLine: { startLine: number; endLine: number } | null;
  readonly scrollTop: number;
  readonly textareaRef: RefObject<HTMLTextAreaElement | null>;
  readonly preRef: RefObject<HTMLPreElement | null>;
  readonly handleChange: (next: string) => void;
  readonly handleKeyDown: (event: ReactKeyboardEvent<HTMLTextAreaElement>) => void;
  readonly handleSelect: () => void;
  readonly handleScroll: () => void;
  readonly revaluate: () => void;
  readonly clearError: () => void;
}

/**
 * Editor behaviour hook. Reads the document from `cadStore`; every mutation is
 * a store action (`setSourceCode` / `syncWithBackend`) so the tree, viewport
 * and future history layer stay consistent.
 */
export function useEditorState(): EditorState {
  const sourceCode = useCadStore((state) => state.sourceCode);
  const setSourceCode = useCadStore((state) => state.setSourceCode);
  const syncWithBackend = useCadStore((state) => state.syncWithBackend);
  const clearLastError = useCadStore((state) => state.clearLastError);
  const lastError = useCadStore((state) => state.lastError);
  const pendingBackendSync = useCadStore((state) => state.pendingBackendSync);
  const steps = useCadStore((state) => state.steps);

  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const preRef = useRef<HTMLPreElement | null>(null);
  const pendingCaretRef = useRef<number | null>(null);
  const highlightTimerRef = useRef<number | null>(null);

  const [activeLine, setActiveLine] = useState(1);
  const [activeColumn, setActiveColumn] = useState(1);
  const [focusedSpan, setFocusedSpan] = useState<FocusedSpan | null>(null);
  const [scrollTop, setScrollTop] = useState(0);

  const lines = useMemo(() => sourceCode.split("\n"), [sourceCode]);
  const tokenLines = useMemo(() => tokenizeLines(sourceCode), [sourceCode]);
  const tokens = useMemo(() => tokenize(sourceCode), [sourceCode]);
  const tokenCount = useMemo(
    () => tokens.reduce((count, token) => (token.type === "whitespace" ? count : count + 1), 0),
    [tokens]
  );

  const diagnostic = useMemo(() => parseKernelDiagnostic(lastError), [lastError]);
  const diagnosticLine = useMemo(
    () => resolveDiagnosticLine(diagnostic, lines.length),
    [diagnostic, lines.length]
  );
  const ownerStepIndex = useMemo(
    () => stepIndexForLine(steps, activeLine),
    [steps, activeLine]
  );
  const ownerStepLine = useMemo(() => {
    const step = ownerStepIndex === null ? undefined : steps[ownerStepIndex];
    if (!step) return null;
    return { startLine: step.source_span.start_line, endLine: step.source_span.end_line };
  }, [steps, ownerStepIndex]);

  /** Scroll the textarea + overlay to a 1-based line. */
  const scrollToLine = useCallback((line: number) => {
    const top = Math.max(0, (line - 1) * EDITOR_LINE_HEIGHT - EDITOR_LINE_HEIGHT);
    const textarea = textareaRef.current;
    if (textarea) textarea.scrollTop = top;
    const pre = preRef.current;
    if (pre) pre.scrollTop = top;
    setScrollTop(top);
  }, []);

  /** Publish the caret line to the tree (`spanLink` reverse channel). */
  const syncCaret = useCallback(() => {
    const textarea = textareaRef.current;
    if (!textarea) return;
    const caret = textarea.selectionStart ?? 0;
    const line = lineAtOffset(textarea.value, caret);
    const column = columnAtOffset(textarea.value, caret);
    setActiveLine((previous) => (previous === line ? previous : line));
    setActiveColumn((previous) => (previous === column ? previous : column));
    publishCursorLine(line);
  }, []);

  /** Tree → editor: scroll to the step's span and highlight it for 1.5 s. */
  useEffect(() => {
    return subscribeSpanFocus((request) => {
      const startLine = request.span.startLine;
      const endLine = request.span.endLine ?? startLine;
      setFocusedSpan({ startLine, endLine, nonce: request.nonce });
      scrollToLine(startLine);
      if (highlightTimerRef.current !== null) {
        window.clearTimeout(highlightTimerRef.current);
      }
      highlightTimerRef.current = window.setTimeout(() => {
        highlightTimerRef.current = null;
        setFocusedSpan(null);
      }, FOCUS_HIGHLIGHT_MS);
    });
  }, [scrollToLine]);

  useEffect(() => {
    return () => {
      if (highlightTimerRef.current !== null) {
        window.clearTimeout(highlightTimerRef.current);
        highlightTimerRef.current = null;
      }
      // The editor is the cursor-line publisher: clear it when it goes away so
      // the tree does not keep a dangling highlight.
      publishCursorLine(null);
    };
  }, []);

  // Restore the caret after a controlled edit made from the keyboard (Tab).
  useLayoutEffect(() => {
    const caret = pendingCaretRef.current;
    if (caret === null) return;
    pendingCaretRef.current = null;
    const textarea = textareaRef.current;
    if (!textarea) return;
    const bounded = Math.min(textarea.value.length, Math.max(0, caret));
    textarea.selectionStart = bounded;
    textarea.selectionEnd = bounded;
    syncCaret();
  }, [sourceCode, syncCaret]);

  const handleChange = useCallback(
    (next: string) => {
      setSourceCode(next);
    },
    [setSourceCode]
  );

  const handleKeyDown = useCallback(
    (event: ReactKeyboardEvent<HTMLTextAreaElement>) => {
      const textarea = event.currentTarget;
      if (event.key === "Tab") {
        event.preventDefault();
        const edit = event.shiftKey
          ? outdent(textarea.value, textarea.selectionStart ?? 0, textarea.selectionEnd ?? 0)
          : insertIndent(textarea.value, textarea.selectionStart ?? 0, textarea.selectionEnd ?? 0);
        if (edit.text !== textarea.value) {
          pendingCaretRef.current = edit.caret;
          setSourceCode(edit.text);
        }
        return;
      }
      if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
        event.preventDefault();
        // Re-evaluation is a *document* action: same path as the evaluate command.
        void syncWithBackend();
      }
    },
    [setSourceCode, syncWithBackend]
  );

  const handleSelect = useCallback(() => {
    syncCaret();
  }, [syncCaret]);

  const handleScroll = useCallback(() => {
    const textarea = textareaRef.current;
    if (!textarea) return;
    setScrollTop(textarea.scrollTop);
    const pre = preRef.current;
    if (pre) {
      pre.scrollTop = textarea.scrollTop;
      pre.scrollLeft = textarea.scrollLeft;
    }
  }, []);

  const revaluate = useCallback(() => {
    void syncWithBackend();
  }, [syncWithBackend]);

  return {
    sourceCode,
    lines,
    tokenLines,
    tokens,
    tokenCount,
    activeLine,
    activeColumn,
    diagnostic,
    diagnosticLine,
    focusedSpan,
    pendingBackendSync,
    lastError,
    stepCount: steps.length,
    ownerStepIndex,
    ownerStepLine,
    scrollTop,
    textareaRef,
    preRef,
    handleChange,
    handleKeyDown,
    handleSelect,
    handleScroll,
    revaluate,
    clearError: clearLastError,
  };
}
