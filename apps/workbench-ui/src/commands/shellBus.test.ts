/**
 * WP-G2 · Shell command-bus seam tests (G1 `commandBus.ts` contract)
 */
import { beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG_COMMANDS } from "./catalog";
import { setCommandHost } from "./host";
import { setCommandNotifier, type CommandNotice } from "./feedback";
import { commandRegistry } from "./registry";
import {
  SHELL_COMMAND_ALIASES,
  commandAvailabilityFor,
  createCommandBus,
  resolveShellCommandId,
} from "./shellBus";
import { resetShortcutScopes } from "../shortcuts/useShortcuts";

beforeEach(() => {
  setCommandHost(null);
  setCommandNotifier(null);
  resetShortcutScopes();
  commandRegistry.reset(CATALOG_COMMANDS);
});

describe("shell command bus", () => {
  it("maps the G1 interim ids onto real G2 commands", () => {
    expect(resolveShellCommandId("command.palette.open")).toBe("help.palette");
    expect(resolveShellCommandId("menu.open")).toBe("file.open");
    expect(resolveShellCommandId("view.isometric")).toBe("view.iso");
    expect(resolveShellCommandId("model.surface")).toBe("model.nurbs");
    expect(resolveShellCommandId("deliver.export")).toBe("deliver.export.stp");
    // Ids that already match stay untouched.
    expect(resolveShellCommandId("model.fillet")).toBe("model.fillet");
  });

  it("reports live, pending and unmapped shell ids honestly", () => {
    expect(commandAvailabilityFor("help.about")).toEqual({ enabled: true });

    const pending = commandAvailabilityFor("view.fit");
    expect(pending.enabled).toBe(false);
    expect(pending.disabledReason ?? "").toContain("G3");

    const unmapped = commandAvailabilityFor("menu.paste");
    expect(unmapped.enabled).toBe(false);
    expect(unmapped.disabledReason ?? "").toContain("不在 G2 命令目录中");
  });

  it("runs through the registry and notifies instead of faking a pending command", async () => {
    const bus = createCommandBus();
    const notices: CommandNotice[] = [];
    setCommandNotifier((notice) => notices.push(notice));

    await bus.run("view.section"); // alias → view.section.toggle (pending)
    expect(notices).toHaveLength(1);
    expect(notices[0].kind).toBe("warning");
    expect(notices[0].description ?? "").toContain("G3");
  });

  it("every alias target exists in the catalog", () => {
    for (const target of Object.values(SHELL_COMMAND_ALIASES)) {
      expect(commandRegistry.get(target), `${target} must exist`).toBeDefined();
    }
  });

  it("subscribes to registry changes (menus re-render when availability flips)", () => {
    const bus = createCommandBus();
    const listener = vi.fn();
    const unsubscribe = bus.subscribe?.(listener);
    expect(typeof unsubscribe).toBe("function");
    commandRegistry.markRecent("model.fillet");
    expect(listener).toHaveBeenCalled();
    unsubscribe?.();
  });
});
