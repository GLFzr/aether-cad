/**
 * WP-G2 · ⌘K palette integration tests
 * ---------------------------------------------------------------------------
 * Mounts the real `<CommandLayer/>` (inside `AppProviders` for the toast/i18n
 * stack) and drives it through real keyboard events: open, filter, run, keep
 * open, Esc, honest pending reasons, context group, Tab argument hint and
 * recent history.
 */
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";

import { AppProviders } from "../components/AppProviders";
import { CommandLayer } from "./CommandLayer";
import { CATALOG_COMMANDS } from "./catalog";
import { setCommandHost } from "./host";
import { setCommandNotifier } from "./feedback";
import { resetOverlays } from "./overlays";
import { commandRegistry } from "./registry";
import { resetShortcutScopes } from "../shortcuts/useShortcuts";
import { useCadStore } from "../store/cadStore";
import { seedMockWorkbenchStore } from "../test/fixtures";

function renderLayer() {
  return render(
    <AppProviders>
      <CommandLayer />
    </AppProviders>
  );
}

function openPalette() {
  fireEvent.keyDown(window, { key: "k", ctrlKey: true });
}

function paletteInput(): HTMLInputElement {
  return screen.getByTestId("command-palette-input") as HTMLInputElement;
}

function optionIds(): string[] {
  return screen
    .queryAllByTestId("command-palette-option")
    .map((option) => option.getAttribute("data-command-id") ?? "");
}

beforeEach(() => {
  resetOverlays();
  resetShortcutScopes();
  setCommandHost(null);
  setCommandNotifier(null);
  commandRegistry.reset(CATALOG_COMMANDS);
  window.localStorage.clear();
});

describe("CommandPalette", () => {
  it("opens with Ctrl/⌘+K, focuses the search box and closes on Escape", () => {
    renderLayer();
    expect(screen.queryByTestId("command-palette")).toBeNull();

    openPalette();
    expect(screen.getByTestId("command-palette")).toBeTruthy();
    expect(screen.getByRole("dialog", { name: "命令面板" })).toBeTruthy();
    expect(document.activeElement).toBe(paletteInput());

    fireEvent.keyDown(paletteInput(), { key: "Escape" });
    expect(screen.queryByTestId("command-palette")).toBeNull();
  });

  it("filters the catalog by title and alias", () => {
    renderLayer();
    openPalette();
    const all = optionIds().length;
    expect(all).toBeGreaterThan(30);

    fireEvent.change(paletteInput(), { target: { value: "剖切" } });
    const filtered = optionIds();
    expect(filtered).toContain("view.section.toggle");
    expect(filtered.length).toBeLessThan(all);

    // Alias search: "bool" hits the three boolean commands.
    fireEvent.change(paletteInput(), { target: { value: "bool" } });
    expect(optionIds()).toEqual(
      expect.arrayContaining(["model.boolean.union", "model.boolean.subtract", "model.boolean.intersect"])
    );
  });

  it("shows the pending reason and refuses to fake execution", async () => {
    seedMockWorkbenchStore();
    const before = useCadStore.getState().sourceCode;
    renderLayer();
    openPalette();
    fireEvent.change(paletteInput(), { target: { value: "剖切开关" } });

    const option = screen
      .queryAllByTestId("command-palette-option")
      .find((candidate) => candidate.getAttribute("data-command-id") === "view.section.toggle");
    expect(option).toBeTruthy();
    expect(option?.getAttribute("data-state")).toBe("pending");
    expect(within(option as HTMLElement).getByTestId("command-palette-reason").textContent).toContain("G3");

    fireEvent.keyDown(paletteInput(), { key: "Enter" });
    // Pending commands stay open (the reason is the answer) and never mutate the doc.
    await waitFor(() => expect(screen.queryByTestId("command-palette")).not.toBeNull());
    expect(useCadStore.getState().sourceCode).toBe(before);
    const toast = await screen.findByTestId("toast");
    expect(toast.textContent ?? "").toContain("命令尚未接线");
  });

  it("keeps the palette open when a row only narrows it (布尔 → 并/减/交, W9 A1-P2-2)", async () => {
    renderLayer();
    openPalette();
    fireEvent.change(paletteInput(), { target: { value: "布尔" } });

    const parent = screen
      .queryAllByTestId("command-palette-option")
      .find((candidate) => candidate.getAttribute("data-command-id") === "model.boolean");
    expect(parent).toBeTruthy();
    fireEvent.click(parent as HTMLElement);

    // The row is an entry point, not a command: the palette must stay open and
    // re-target itself to the three variants instead of silently vanishing.
    await waitFor(() => expect(screen.queryByTestId("command-palette")).not.toBeNull());
    expect(optionIds()).toEqual(
      expect.arrayContaining([
        "model.boolean.union",
        "model.boolean.subtract",
        "model.boolean.intersect",
      ])
    );
  });

  it("executes a live command with Enter and closes the palette", async () => {
    renderLayer();
    openPalette();
    fireEvent.change(paletteInput(), { target: { value: "关于" } });
    fireEvent.keyDown(paletteInput(), { key: "Enter" });

    await waitFor(() => expect(screen.queryByTestId("command-palette")).toBeNull());
    expect(screen.getByTestId("about-dialog")).toBeTruthy();
  });

  it("keeps the palette open with Alt+Enter and records recent use", async () => {
    renderLayer();
    openPalette();
    fireEvent.change(paletteInput(), { target: { value: "全屏" } });
    fireEvent.keyDown(paletteInput(), { key: "Enter", altKey: true });

    await waitFor(() => expect(commandRegistry.getRecentIds()[0]).toBe("view.fullscreen"));
    expect(screen.queryByTestId("command-palette")).not.toBeNull();

    // Reopening shows the recent group.
    fireEvent.keyDown(paletteInput(), { key: "Escape" });
    openPalette();
    expect(screen.getByText("最近使用")).toBeTruthy();
    expect(optionIds()).toContain("view.fullscreen");
  });

  it("adds a context group when faces are selected", () => {
    seedMockWorkbenchStore();
    const state = useCadStore.getState();
    const stepIndex = state.steps.findIndex((candidate) => candidate.faces.length >= 1);
    const step = state.steps[stepIndex];
    useCadStore.setState({ activeStepIndex: stepIndex, selectedFaceIds: [step.faces[0].face_id] });
    renderLayer();
    openPalette();
    // The group heading is "上下文"; each option also shows its group label, so
    // at least two occurrences must exist.
    expect(screen.getAllByText("上下文").length).toBeGreaterThanOrEqual(2);
    expect(optionIds()).toContain("context.face.metrics");
  });

  it("registers and runs a context command from the palette (G2 review P0-1)", async () => {
    seedMockWorkbenchStore();
    useCadStore.setState({ selectedFaceIds: [2] });
    expect(commandRegistry.get("context.face.metrics")).toBeUndefined();
    renderLayer();
    openPalette();
    await waitFor(() => expect(optionIds()).toContain("context.face.metrics"));
    const option = screen
      .queryAllByTestId("command-palette-option")
      .find((node) => node.getAttribute("data-command-id") === "context.face.metrics");
    expect(option).toBeTruthy();
    fireEvent.click(option!);
    // The palette synthesises context commands per selection: dispatch must register
    // them first instead of hitting an unknown id (and silently doing nothing).
    await waitFor(() => expect(commandRegistry.get("context.face.metrics")).toBeDefined());
  });

  it("shows the argument hint on Tab for a parameterized command", () => {
    renderLayer();
    openPalette();
    fireEvent.change(paletteInput(), { target: { value: "圆角" } });
    expect(optionIds()[0]).toBe("model.fillet");
    fireEvent.keyDown(paletteInput(), { key: "Tab" });
    const hint = screen.getByTestId("command-palette-argument-hint");
    expect(hint.textContent ?? "").toContain("radius");
  });
});
