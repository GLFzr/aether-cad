import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { useCadStore } from "../../store/cadStore";
import { TREE_TEST_SOURCE, makeTreeSteps, lineStartByte } from "../tree/fixtures";
import { CodeEditorPanel } from "./CodeEditorPanel";
import { CodeEditorSlotPanel } from "./CodeEditorSlotPanel";
import {
  focusSpan,
  getCursorLine,
  resetSpanLinkForTests,
} from "./spanLink";
import { EDITOR_LINE_HEIGHT, insertIndent, lineAtOffset, outdent } from "./useEditorState";

function seedEditorStore(
  overrides: Partial<ReturnType<typeof useCadStore.getState>> = {}
): void {
  useCadStore.setState({
    sourceCode: TREE_TEST_SOURCE,
    parameters: [],
    steps: makeTreeSteps(),
    activeStepIndex: 0,
    mockMode: false,
    mockDataReady: true,
    backendStatus: "offline",
    pendingBackendSync: false,
    lastError: null,
    ...overrides,
  });
}

beforeEach(() => {
  resetSpanLinkForTests();
  seedEditorStore();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("CodeEditorPanel · rendering and store binding", () => {
  it("renders the store document, line numbers and highlighted tokens", () => {
    render(<CodeEditorPanel />);
    const textarea = screen.getByTestId("editor-textarea") as HTMLTextAreaElement;
    expect(textarea.value).toBe(TREE_TEST_SOURCE);

    const gutterLines = screen.getByTestId("editor-gutter").querySelectorAll("[data-line-number]");
    expect(gutterLines).toHaveLength(TREE_TEST_SOURCE.split("\n").length);
    expect(gutterLines[0]?.getAttribute("data-line-number")).toBe("1");

    const highlight = screen.getByTestId("editor-highlight");
    expect(highlight.querySelector('[data-token-type="keyword"]')).toBeTruthy();
    expect(highlight.querySelector('[data-token-type="operator"]')).toBeTruthy();
    expect(highlight.querySelector('[data-token-type="comment"]')).toBeTruthy();
    expect(highlight.querySelectorAll("[data-editor-line]")).toHaveLength(5);
  });

  it("mirrors store changes (parameter rewrite / command edit) — no second buffer", () => {
    render(<CodeEditorPanel />);
    const textarea = screen.getByTestId("editor-textarea") as HTMLTextAreaElement;

    act(() => useCadStore.setState({ sourceCode: "let fresh = box(dx = 1mm);" }));

    expect(textarea.value).toBe("let fresh = box(dx = 1mm);");
    expect(screen.getByTestId("editor-gutter").querySelectorAll("[data-line-number]")).toHaveLength(
      1
    );
  });

  it("shows the pending-backend progress bar only while the store is waiting", () => {
    render(<CodeEditorPanel />);
    expect(screen.getByTestId("editor-pending-bar").getAttribute("aria-hidden")).toBe("true");

    act(() => useCadStore.setState({ pendingBackendSync: true }));
    expect(screen.getByTestId("editor-pending-bar").getAttribute("aria-hidden")).toBeNull();
    expect(screen.getByTestId("editor-sync-state").textContent).toContain("等待内核确认");
  });
});

describe("CodeEditorPanel · keyboard behaviour", () => {
  it("inserts two spaces on Tab and restores the caret", () => {
    render(<CodeEditorPanel />);
    const textarea = screen.getByTestId("editor-textarea") as HTMLTextAreaElement;
    fireEvent.keyDown(textarea, { key: "Tab" });

    expect(useCadStore.getState().sourceCode).toBe(`  ${TREE_TEST_SOURCE}`);
    expect(textarea.selectionStart).toBe(2);
  });

  it("outdents on Shift+Tab", () => {
    seedEditorStore({ sourceCode: "  let a = 1mm;" });
    render(<CodeEditorPanel />);
    const textarea = screen.getByTestId("editor-textarea") as HTMLTextAreaElement;
    textarea.selectionStart = 3;
    textarea.selectionEnd = 3;
    fireEvent.keyDown(textarea, { key: "Tab", shiftKey: true });
    expect(useCadStore.getState().sourceCode).toBe("let a = 1mm;");
  });

  it("re-evaluates on Ctrl+Enter and ⌘+Enter through syncWithBackend", () => {
    const syncMock = vi.fn(async () => undefined);
    useCadStore.setState({ syncWithBackend: syncMock });
    render(<CodeEditorPanel />);
    const textarea = screen.getByTestId("editor-textarea") as HTMLTextAreaElement;

    fireEvent.keyDown(textarea, { key: "Enter", ctrlKey: true });
    fireEvent.keyDown(textarea, { key: "Enter", metaKey: true });

    expect(syncMock).toHaveBeenCalledTimes(2);
  });

  it("re-evaluates from the header button", () => {
    const syncMock = vi.fn(async () => undefined);
    useCadStore.setState({ syncWithBackend: syncMock });
    render(<CodeEditorPanel />);
    fireEvent.click(screen.getByTestId("editor-revaluate"));
    expect(syncMock).toHaveBeenCalledTimes(1);
  });
});

describe("CodeEditorPanel · kernel-text diagnostics (honest limits)", () => {
  it("marks the parsed line and labels the source of the location", () => {
    seedEditorStore({ lastError: "Syntax error at 4:5: expected ')'" });
    render(<CodeEditorPanel />);

    const banner = screen.getByTestId("editor-error-banner");
    expect(banner.textContent).toContain("Syntax error at 4:5");
    expect(banner.textContent).toContain("错误位置来自内核报错文本");
    expect(screen.getByTestId("editor-error-location").textContent).toContain("L4:5");

    const dot = screen.getByTestId("editor-diagnostic-dot");
    expect(dot.getAttribute("title")).toContain("Syntax error at 4:5");
    const markedLine = document.querySelector('[data-line-number="4"]');
    expect(markedLine?.getAttribute("data-diagnostic-line")).toBe("true");
    const overlay = document.querySelector('[data-editor-line="4"]');
    expect(overlay?.getAttribute("data-diagnostic-line")).toBe("true");
  });

  it("does not invent a line when the error text has no location", () => {
    seedEditorStore({ lastError: "kernel exploded while tessellating" });
    render(<CodeEditorPanel />);
    expect(screen.queryByTestId("editor-diagnostic-dot")).toBeNull();
    expect(screen.getByTestId("editor-error-no-location").textContent).toContain("未给出可解析的行号");
  });
});

describe("CodeEditorPanel · spanLink integration", () => {
  it("scrolls to and highlights the focused span for 1.5 s", () => {
    vi.useFakeTimers();
    render(<CodeEditorPanel />);
    const textarea = screen.getByTestId("editor-textarea") as HTMLTextAreaElement;

    act(() => focusSpan({ startLine: 5, endLine: 5 }));

    const highlighted = document.querySelector('[data-editor-line="5"]');
    expect(highlighted?.getAttribute("data-highlighted")).toBe("true");
    expect(textarea.scrollTop).toBe((5 - 1) * EDITOR_LINE_HEIGHT - EDITOR_LINE_HEIGHT);

    act(() => vi.advanceTimersByTime(1600));
    expect(document.querySelector('[data-editor-line="5"]')?.getAttribute("data-highlighted")).toBeNull();
  });

  it("publishes the caret line so the tree can follow the editor", () => {
    render(<CodeEditorPanel />);
    const textarea = screen.getByTestId("editor-textarea") as HTMLTextAreaElement;

    act(() => {
      textarea.selectionStart = lineStartByte(TREE_TEST_SOURCE, 4) + 2;
      textarea.selectionEnd = textarea.selectionStart;
      fireEvent.select(textarea);
    });

    expect(getCursorLine()).toBe(4);
    expect(screen.getByTestId("editor-position").textContent).toContain("行 4");
  });
});

describe("CodeEditorPanel · pure editing helpers", () => {
  it("computes caret lines and columns", () => {
    const text = "abc\ndef";
    expect(lineAtOffset(text, 0)).toBe(1);
    expect(lineAtOffset(text, 3)).toBe(1);
    expect(lineAtOffset(text, 4)).toBe(2);
    expect(lineAtOffset(text, 999)).toBe(2);
  });

  it("inserts indentation at the caret and indents selections", () => {
    expect(insertIndent("ab", 1, 1)).toEqual({ text: "a  b", caret: 3 });
    expect(insertIndent("x\ny", 0, 3)).toEqual({ text: "  x\n  y", caret: 2 });
  });

  it("outdents only one leading indent level", () => {
    expect(outdent("    x", 5, 5)).toEqual({ text: "  x", caret: 3 });
    expect(outdent("x", 1, 1)).toEqual({ text: "x", caret: 1 });
  });
});

describe("CodeEditorSlotPanel · G1 panelApi integration", () => {
  it("renders the editor bare so the dock keeps exactly one title row", () => {
    render(<CodeEditorSlotPanel />);
    expect(screen.getByTestId("editor-textarea")).toBeTruthy();
    expect(screen.queryByTestId("panel")).toBeNull();
    expect(screen.queryByText("AetherScript")).toBeNull();
  });
});
