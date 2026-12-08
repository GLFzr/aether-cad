/**
 * WP-G2 · Viewport command-line integration tests
 * ---------------------------------------------------------------------------
 * Exercises the three input modes against the real store + registry:
 *  - mode command → registry dispatch (pending explains itself, live calls host),
 *  - DSL direct write → real `cadStore.sourceCode` edit + `/api/evaluate` sync,
 *  - illegal DSL → red in-line reason, source untouched,
 *  - history (↑/↓) and Tab completion.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";

import { LineEditor } from "./LineEditor";
import { CATALOG_COMMANDS } from "../../commands/catalog";
import { setCommandHost } from "../../commands/host";
import { setCommandNotifier } from "../../commands/feedback";
import { resetOverlays } from "../../commands/overlays";
import { commandRegistry } from "../../commands/registry";
import { useCadStore } from "../../store/cadStore";
import { seedLiveWorkbenchStore } from "../../test/fixtures";
import { resetShortcutScopes } from "../../shortcuts/useShortcuts";

function jsonResponse(payload: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    headers: { get: () => "application/json" },
    json: async () => payload,
    text: async () => JSON.stringify(payload),
    arrayBuffer: async () => new ArrayBuffer(0),
  } as unknown as Response;
}

function input(): HTMLInputElement {
  return screen.getByTestId("line-editor-input") as HTMLInputElement;
}

function typeAndEnter(text: string) {
  fireEvent.change(input(), { target: { value: text } });
  fireEvent.keyDown(input(), { key: "Enter" });
}

function message(): HTMLElement | null {
  return screen.queryByTestId("line-editor-message");
}

beforeEach(() => {
  resetOverlays();
  resetShortcutScopes();
  setCommandHost(null);
  setCommandNotifier(null);
  commandRegistry.reset(CATALOG_COMMANDS);
  window.localStorage.clear();
});

describe("LineEditor", () => {
  it("dispatches a mode command and explains a pending result in-line", async () => {
    seedLiveWorkbenchStore();
    render(<LineEditor />);
    typeAndEnter("style shaded");

    await waitFor(() => expect(message()).not.toBeNull());
    expect(message()?.getAttribute("data-kind")).toBe("error");
    expect(message()?.textContent ?? "").toContain("尚未接线");
    expect(message()?.textContent ?? "").toContain("G3");
  });

  it("runs a mode command through the registered viewport host", async () => {
    seedLiveWorkbenchStore();
    const setDisplayStyle = vi.fn();
    setCommandHost({ viewport: { setDisplayStyle } });
    render(<LineEditor />);
    typeAndEnter("style edges");

    await waitFor(() => expect(setDisplayStyle).toHaveBeenCalledWith("edges"));
    await waitFor(() => expect(message()?.getAttribute("data-kind")).toBe("info"));
    expect(message()?.textContent ?? "").toContain("已执行");
    expect(input().value).toBe("");
  });

  it("writes a DSL line into cadStore.sourceCode and triggers /api/evaluate", async () => {
    seedLiveWorkbenchStore();
    const fetchMock = vi.fn(async () => jsonResponse({ snapshots: [], parameters: [] }));
    vi.stubGlobal("fetch", fetchMock);
    const before = useCadStore.getState().sourceCode;
    render(<LineEditor />);

    typeAndEnter("box(dx = 10mm, dy = 20mm, dz = 30mm)");

    await waitFor(() => expect(fetchMock).toHaveBeenCalled());
    const after = useCadStore.getState().sourceCode;
    expect(after).not.toBe(before);
    expect(after).toContain("let box_1 = box(dx = 10mm, dy = 20mm, dz = 30mm);");
    const evaluateCall = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
    expect(String(evaluateCall[0])).toContain("/api/evaluate");
    expect(String(evaluateCall[1].body)).toContain("box_1");
    await waitFor(() => expect(message()?.getAttribute("data-kind")).toBe("info"));
  });

  it("rejects an illegal DSL operator with an in-line red reason and no source change", async () => {
    seedLiveWorkbenchStore();
    const before = useCadStore.getState().sourceCode;
    render(<LineEditor />);

    typeAndEnter("hole(center = [1mm, 2mm, 0mm])");

    await waitFor(() => expect(message()).not.toBeNull());
    expect(message()?.getAttribute("data-kind")).toBe("error");
    expect(message()?.textContent ?? "").toContain("不支持");
    expect(message()?.textContent ?? "").toContain("drill_hole");
    expect(useCadStore.getState().sourceCode).toBe(before);
  });

  it("walks history with ↑/↓", async () => {
    seedLiveWorkbenchStore();
    render(<LineEditor />);
    typeAndEnter("badcmd");
    await waitFor(() => expect(message()).not.toBeNull());
    typeAndEnter("style shaded");
    await waitFor(() => expect(message()?.textContent ?? "").toContain("尚未接线"));

    fireEvent.keyDown(input(), { key: "ArrowUp" });
    expect(input().value).toBe("style shaded");
    fireEvent.keyDown(input(), { key: "ArrowUp" });
    expect(input().value).toBe("badcmd");
    fireEvent.keyDown(input(), { key: "ArrowDown" });
    expect(input().value).toBe("style shaded");
  });

  it("completes a mode command with Tab", () => {
    seedLiveWorkbenchStore();
    render(<LineEditor />);
    fireEvent.change(input(), { target: { value: "sec" } });
    fireEvent.keyDown(input(), { key: "Tab" });
    expect(input().value).toBe("section");
    fireEvent.keyDown(input(), { key: "Escape" });
    expect(input().value).toBe("");
    expect(message()).toBeNull();
  });
});
