/**
 * WP-G2 · Shortcut help sheet tests (F1 / `?`)
 */
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";

import { AppProviders } from "../components/AppProviders";
import { CommandLayer } from "./CommandLayer";
import { CATALOG_COMMANDS } from "./catalog";
import { setCommandHost } from "./host";
import { setCommandNotifier } from "./feedback";
import { resetOverlays } from "./overlays";
import { commandRegistry } from "./registry";
import { resetShortcutScopes } from "../shortcuts/useShortcuts";

function renderLayer() {
  return render(
    <AppProviders>
      <CommandLayer />
    </AppProviders>
  );
}

beforeEach(() => {
  resetOverlays();
  resetShortcutScopes();
  setCommandHost(null);
  setCommandNotifier(null);
  commandRegistry.reset(CATALOG_COMMANDS);
  window.localStorage.clear();
});

describe("ShortcutHelpDialog", () => {
  it("opens with F1 and lists every command with its status reason", () => {
    renderLayer();
    fireEvent.keyDown(window, { key: "F1" });

    expect(screen.getByRole("dialog", { name: "键盘快捷键" })).toBeTruthy();
    const rows = screen.getAllByTestId("shortcut-help-row");
    expect(rows.length).toBeGreaterThanOrEqual(30);

    // Honesty: at least one row is pending and carries the reason text.
    const pendingRow = rows.find((row) => row.getAttribute("data-state") === "pending");
    expect(pendingRow).toBeTruthy();
    const reason = pendingRow?.querySelector('[data-testid="shortcut-help-reason"]');
    expect((reason?.textContent ?? "").length).toBeGreaterThan(0);

    // The conflict-resolution note is part of the sheet (teaching device).
    expect(screen.getByTestId("shortcut-help-conflicts").textContent).toContain("F = 适配视图");
  });

  it("filters rows by command title and closes on Escape", () => {
    renderLayer();
    fireEvent.keyDown(window, { key: "F1" });
    const all = screen.getAllByTestId("shortcut-help-row").length;

    const search = screen.getByTestId("shortcut-help-search");
    fireEvent.change(search, { target: { value: "圆角" } });

    const filtered = screen.getAllByTestId("shortcut-help-row");
    expect(filtered.length).toBeLessThan(all);
    expect(
      filtered.some((row) => row.getAttribute("data-command-id") === "model.fillet")
    ).toBe(true);

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "键盘快捷键" })).toBeNull();
  });
});
