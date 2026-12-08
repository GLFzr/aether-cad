/**
 * AETHER-CAD · Phase-17 integration tests (Lead-owned)
 * ============================================================================
 * The per-work-package suites cover their own components; these cases pin the
 * *wiring* that only exists in the integration wave:
 *
 *  1. `WorkbenchRuntime` registers exactly one panel set (tree+code / inspector /
 *     timeline) and removes it on unmount (no leaked dock content),
 *  2. the command host becomes live once the viewport/shell capabilities land,
 *  3. ⌘K opens the real command palette from G2 (not a toast placeholder),
 *  4. the demo deep link (`?sample=plate`) drives a real kernel evaluation.
 */
import React from "react";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AppProviders } from "../components/AppProviders";
import { getPanels, resetPanelRegistry } from "../layout/panelApi";
import { getCommandHost, setCommandHost } from "../commands/host";
import { commandRegistry } from "../commands/registry";
import { useCadStore } from "../store/cadStore";
import { importWorkspaceEffect, WorkbenchRuntime, SAMPLE_PLATE_SOURCE } from "./WorkbenchRuntime";

function renderRuntime() {
  return render(
    <AppProviders>
      <WorkbenchRuntime />
    </AppProviders>
  );
}

describe("workbench runtime wiring", () => {
  beforeEach(() => {
    localStorage.clear();
    resetPanelRegistry();
    setCommandHost(null);
    useCadStore.setState({ sourceCode: "", steps: [], activeStepIndex: 0 });
  });

  afterEach(() => {
    resetPanelRegistry();
    setCommandHost(null);
    vi.restoreAllMocks();
  });

  it("registers the three dock panel sets and clears them on unmount", () => {
    const view = renderRuntime();
    expect(getPanels("left").map((panel) => panel.id)).toEqual(["feature-tree", "code-editor"]);
    expect(getPanels("right").map((panel) => panel.id)).toEqual(["inspector"]);
    expect(getPanels("bottom").map((panel) => panel.id)).toEqual(["timeline"]);

    view.unmount();
    expect(getPanels("left")).toHaveLength(0);
    expect(getPanels("right")).toHaveLength(0);
    expect(getPanels("bottom")).toHaveLength(0);
  });

  it("publishes shell capability objects to the command layer (no fake host)", () => {
    renderRuntime();
    const host = getCommandHost();
    expect(typeof host.panels?.toggle).toBe("function");
    expect(typeof host.timeline?.toggleDrawer).toBe("function");
    expect(typeof host.delivery?.openExportPanel).toBe("function");
    expect(typeof host.diagnostics?.openCapabilities).toBe("function");
    // The viewport capabilities only exist once a live engine mounted, so they must
    // stay absent here instead of being stubbed with no-ops.
    expect(host.viewport?.fit).toBeUndefined();
  });

  it("opens the real ⌘K palette (not a placeholder toast)", () => {
    renderRuntime();
    act(() => {
      fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    });
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("keeps the demo deep link honest: the sample text goes through the real evaluate path", async () => {
    const syncSpy = vi
      .spyOn(useCadStore.getState(), "syncWithBackend")
      .mockResolvedValue(undefined);
    const previous = window.location.search;
    window.history.replaceState({}, "", "/?sample=plate");
    try {
      renderRuntime();
      await waitFor(() => expect(useCadStore.getState().sourceCode).toContain("drill_hole"));
      expect(useCadStore.getState().sourceCode).toBe(SAMPLE_PLATE_SOURCE);
      expect(syncSpy).toHaveBeenCalledWith(SAMPLE_PLATE_SOURCE);
    } finally {
      window.history.replaceState({}, "", previous || "/");
      syncSpy.mockRestore();
    }
  });
});

describe("import workspace effect (G6 review P1-2)", () => {
  const step = (activated?: boolean) => ({ activated } as never);
  const summary = {} as never;

  it("only a STEP import the kernel activated may replace the workspace", () => {
    expect(importWorkspaceEffect("step", step(true))).toBe("activated");
    expect(importWorkspaceEffect("step", step(undefined))).toBe("activated");
    expect(importWorkspaceEffect("step", step(false))).toBe("importedOnly");
  });

  it("DXF/IGES answers are summaries and must never wipe the document", () => {
    expect(importWorkspaceEffect("dxf", summary)).toBe("none");
    expect(importWorkspaceEffect("iges", summary)).toBe("none");
  });
});
