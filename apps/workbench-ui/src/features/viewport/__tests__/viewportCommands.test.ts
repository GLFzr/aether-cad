/**
 * viewportCommands tests: the exported command table works with and without a
 * mounted engine, keyboard mapping respects OS chords, and the context menu
 * carries honest disabled reasons.
 */

import { beforeEach, describe, expect, it, vi } from "vitest";
import { resetViewportStore, useViewportStore } from "../../../store/viewportStore";
import {
  contextMenuItems,
  matchViewportKey,
  registerViewportCommandHandlers,
  runViewportCommand,
  viewportCommands,
} from "../viewportCommands";
import type { ViewportContextMenuContext } from "../types";

const EMPTY_CONTEXT: ViewportContextMenuContext = {
  selectedFaceCount: 0,
  selectedEdgeCount: 0,
  displayStyle: "shaded",
  projection: "perspective",
  sectionEnabled: false,
  tool: "select",
};

describe("viewportCommands", () => {
  beforeEach(() => {
    resetViewportStore();
  });

  it("maps the documented keys to commands and ignores OS chords", () => {
    expect(matchViewportKey({ key: "f" })).toBe("fit");
    expect(matchViewportKey({ key: "F" })).toBe("fit");
    expect(matchViewportKey({ key: "1" })).toBe("view.front");
    expect(matchViewportKey({ key: "7" })).toBe("view.bottom");
    expect(matchViewportKey({ key: "x" })).toBe("section.toggle");
    expect(matchViewportKey({ key: "X", shiftKey: true })).toBe("section.flip");
    expect(matchViewportKey({ key: "w" })).toBe("display.next");
    expect(matchViewportKey({ key: "v" })).toBe("viewcube.toggle");
    expect(matchViewportKey({ key: "g" })).toBe("grid.toggle");
    // 03 §2.3: plain P is G2's pattern command; projection is ⇧P.
    expect(matchViewportKey({ key: "p" })).toBeNull();
    expect(matchViewportKey({ key: "P", shiftKey: true })).toBe("projection.toggle");
    // standard views: 03 order (1 front, 2 top, 3 right, 4 iso, 5 back, 6 left, 7 bottom)
    expect(matchViewportKey({ key: "2" })).toBe("view.top");
    expect(matchViewportKey({ key: "3" })).toBe("view.right");
    expect(matchViewportKey({ key: "4" })).toBe("view.iso");
    expect(matchViewportKey({ key: "5" })).toBe("view.back");
    expect(matchViewportKey({ key: "6" })).toBe("view.left");
    expect(matchViewportKey({ key: "Escape" })).toBe("tool.cancel");
    expect(matchViewportKey({ key: "q" })).toBeNull();
    expect(matchViewportKey({ key: "f", ctrlKey: true })).toBeNull();
    expect(matchViewportKey({ key: "f", metaKey: true })).toBeNull();
    expect(matchViewportKey({ key: "f", altKey: true })).toBeNull();
  });

  it("runs store-level commands without a mounted viewport", () => {
    expect(runViewportCommand("display.next")).toBe(true);
    expect(useViewportStore.getState().displayStyle).toBe("shaded-edges");
    runViewportCommand("display.wireframe");
    expect(useViewportStore.getState().displayStyle).toBe("wireframe");

    runViewportCommand("projection.toggle");
    expect(useViewportStore.getState().projection).toBe("orthographic");

    expect(useViewportStore.getState().showViewCube).toBe(true);
    runViewportCommand("viewcube.toggle");
    expect(useViewportStore.getState().showViewCube).toBe(false);

    runViewportCommand("section.toggle");
    expect(useViewportStore.getState().section.enabled).toBe(true);
    runViewportCommand("section.flip");
    expect(useViewportStore.getState().section.flipped).toBe(true);
    runViewportCommand("section.axis.next");
    expect(useViewportStore.getState().section.axis).toBe("x");
  });

  it("delegates engine-level commands to the mounted viewport handlers", () => {
    expect(runViewportCommand("fit")).toBe(false);
    expect(runViewportCommand("selection.clear")).toBe(false);

    const fit = vi.fn();
    const setStandardView = vi.fn();
    const clearSelection = vi.fn();
    const unregister = registerViewportCommandHandlers({ fit, setStandardView, clearSelection });

    expect(viewportCommands.fit.run()).toBe(true);
    expect(fit).toHaveBeenCalledTimes(1);
    expect(runViewportCommand("view.front")).toBe(true);
    expect(setStandardView).toHaveBeenCalledWith("front");
    expect(runViewportCommand("selection.clear")).toBe(true);
    expect(clearSelection).toHaveBeenCalledTimes(1);

    unregister();
    expect(runViewportCommand("fit")).toBe(false);
  });

  it("describes the context menu with disabled reasons and checked styles", () => {
    const items = contextMenuItems(EMPTY_CONTEXT);
    const ids = items.map((item) => item.id);
    expect(ids).toContain("fit");
    expect(ids).toContain("view.front");
    expect(ids).toContain("view.iso");
    expect(ids).toContain("display.wireframe");
    expect(ids).toContain("section.toggle");
    expect(ids).toContain("selection.clear");

    const clear = items.find((item) => item.id === "selection.clear");
    expect(clear?.disabled).toBe(true);
    expect(clear?.disabledReason).toBeTruthy();

    const shaded = items.find((item) => item.id === "display.shaded");
    expect(shaded?.checked).toBe(true);

    const withSelection = contextMenuItems({ ...EMPTY_CONTEXT, selectedFaceCount: 2 });
    expect(withSelection.find((item) => item.id === "selection.clear")?.disabled).toBe(false);
  });

  it("exports complete, renderable command metadata for the G2 registry", () => {
    const all = Object.values(viewportCommands);
    expect(all.length).toBeGreaterThanOrEqual(20);
    for (const command of all) {
      expect(command.id).toBeTruthy();
      expect(command.title.length).toBeGreaterThan(0);
      expect(typeof command.run).toBe("function");
    }
    expect(viewportCommands.fit.keys).toContain("F");
    // 03 §2.3 order: 1 front, 2 top, 3 right, 4 iso, 5 back, 6 left, 7 bottom
    expect(viewportCommands["view.iso"].keys).toContain("4");
    expect(viewportCommands["view.bottom"].keys).toContain("7");
    expect(viewportCommands["section.toggle"].keys).toContain("X");
  });
});
