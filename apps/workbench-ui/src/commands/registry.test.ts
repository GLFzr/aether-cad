/**
 * WP-G2 · Command registry tests
 * ---------------------------------------------------------------------------
 * Covers: register/replace, descriptor validation (honesty rules), the
 * three-state resolver (live / pending / disabled), dispatch semantics (pending
 * and disabled NEVER execute, failures are reported), search tiers and
 * recent-use persistence.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG_COMMANDS } from "./catalog";
import { setCommandHost } from "./host";
import { setCommandNotifier, type CommandNotice } from "./feedback";
import { resetOverlays } from "./overlays";
import { CommandRegistry, RECENT_STORAGE_KEY, commandRegistry } from "./registry";
import { resetShortcutScopes } from "../shortcuts/useShortcuts";
import type { Command } from "./types";

/** Minimal Storage double for the recent-use persistence tests. */
function createMemoryStorage(): Storage {
  const map = new Map<string, string>();
  return {
    get length() {
      return map.size;
    },
    clear: () => map.clear(),
    getItem: (key: string) => map.get(key) ?? null,
    key: (index: number) => [...map.keys()][index] ?? null,
    removeItem: (key: string) => {
      map.delete(key);
    },
    setItem: (key: string, value: string) => {
      map.set(key, value);
    },
  };
}

function notices(): { captured: CommandNotice[]; spy: ReturnType<typeof vi.fn> } {
  const captured: CommandNotice[] = [];
  const spy = vi.fn((notice: CommandNotice) => {
    captured.push(notice);
  });
  setCommandNotifier(spy);
  return { captured, spy };
}

beforeEach(() => {
  setCommandHost(null);
  setCommandNotifier(null);
  resetOverlays();
  resetShortcutScopes();
  commandRegistry.reset(CATALOG_COMMANDS);
});

describe("CommandRegistry · registration", () => {
  it("registers a command and replaces it when the same id is registered again", () => {
    const registry = new CommandRegistry({ skipValidation: true });
    const base: Command = { id: "test.one", titleKey: "model.box", category: "model" };
    registry.register(base);
    expect(registry.get("test.one")?.titleKey).toBe("model.box");

    registry.register({ ...base, titleKey: "model.shell", aliases: ["replaced"] });
    expect(registry.get("test.one")?.titleKey).toBe("model.shell");
    expect(registry.get("test.one")?.aliases).toEqual(["replaced"]);
    expect(registry.size).toBe(1);
  });

  it("rejects a disabled command without a reason (G0 honesty rule)", () => {
    const registry = new CommandRegistry({ skipValidation: true });
    expect(() =>
      registry.register({ id: "test.off", titleKey: "model.box", category: "model", enabled: false })
    ).toThrow(/disabledReasonKey/);
  });

  it("rejects a command with requirements but no pending reason (G2 honesty rule)", () => {
    const registry = new CommandRegistry({ skipValidation: true });
    expect(() =>
      registry.register({
        id: "test.pending",
        titleKey: "model.box",
        category: "view",
        requires: [{ wp: "G3", capability: "viewport.fit", isAvailable: () => false }],
      })
    ).toThrow(/pendingReason/);
  });

  it("rejects an availability gate without an unavailable reason", () => {
    const registry = new CommandRegistry({ skipValidation: true });
    expect(() =>
      registry.register({
        id: "test.gate",
        titleKey: "model.box",
        category: "model",
        available: () => false,
      })
    ).toThrow(/unavailableReason/);
  });
});

describe("CommandRegistry · honest state resolution", () => {
  it("flips a viewport command from pending to live when the G3 host registers", () => {
    const before = commandRegistry.resolveState("view.fit");
    expect(before.kind).toBe("pending");
    expect(before.reason ?? "").toContain("G3");
    expect(before.shortcut).toBe("F");

    const fit = vi.fn();
    setCommandHost({ viewport: { fit } });

    const after = commandRegistry.resolveState("view.fit");
    expect(after.kind).toBe("live");
    expect(after.reason).toBeUndefined();
  });

  it("reports disabled (contextual) with the configured reason", () => {
    const state = commandRegistry.resolveState("deliver.export.stp");
    expect(state.kind).toBe("disabled");
    expect(state.reason ?? "").toContain("源码为空");
  });

  it("keeps explicitly refused capabilities disabled with their documented reason", () => {
    for (const id of ["model.mate", "model.insertComponent", "inspect.interference", "deliver.export.igs"]) {
      const state = commandRegistry.resolveState(id);
      expect(state.kind).toBe("disabled");
      expect((state.reason ?? "").length).toBeGreaterThan(0);
    }
    // Six-state contract: crate-only capabilities are `library-only`, contextual
    // unavailability is a `refused`, and a wiring gap is grey `unknown`.
    for (const id of ["model.mate", "model.insertComponent", "inspect.interference"]) {
      expect(commandRegistry.resolveState(id).statusKind).toBe("library-only");
    }
    expect(commandRegistry.resolveState("deliver.export.stp").statusKind).toBe("refused");
    expect(commandRegistry.resolveState("view.fit").statusKind).toBe("unknown");
  });
});

describe("CommandRegistry · dispatch", () => {
  it("does not execute a pending command and reports the missing wiring", async () => {
    const execute = vi.fn();
    commandRegistry.register({
      id: "test.pending",
      titleKey: "menu.commandPalette",
      category: "view",
      requires: [{ wp: "G3", capability: "viewport.fit", isAvailable: () => false }],
      pendingReason: "cmd.pending.viewport",
      execute,
    });
    const { captured } = notices();

    const result = await commandRegistry.dispatch("test.pending");

    expect(result.outcome).toBe("pending");
    expect(execute).not.toHaveBeenCalled();
    expect(captured).toHaveLength(1);
    expect(captured[0].kind).toBe("warning");
    expect(captured[0].description ?? "").toContain("G3");
    expect(commandRegistry.getRecentIds()).not.toContain("test.pending");
  });

  it("does not execute a disabled command and explains why", async () => {
    const execute = vi.fn();
    commandRegistry.register({
      id: "test.disabled",
      titleKey: "menu.commandPalette",
      category: "model",
      enabled: false,
      disabledReasonKey: "cmd.disabled.assemblyRefused",
      execute,
    });
    const { captured } = notices();

    const result = await commandRegistry.dispatch("test.disabled");

    expect(result.outcome).toBe("disabled");
    expect(execute).not.toHaveBeenCalled();
    expect(captured[0].description ?? "").toContain("装配 DSL");
  });

  it("runs a live command, marks it recent, and turns a thrown error into a failed outcome", async () => {
    const ok = vi.fn();
    commandRegistry.register({
      id: "test.ok",
      titleKey: "menu.commandPalette",
      category: "help",
      execute: ok,
    });
    const result = await commandRegistry.dispatch("test.ok", { source: "api" });
    expect(result.outcome).toBe("executed");
    expect(ok).toHaveBeenCalledTimes(1);
    expect(commandRegistry.getRecentIds()[0]).toBe("test.ok");

    commandRegistry.register({
      id: "test.boom",
      titleKey: "menu.commandPalette",
      category: "help",
      execute: () => {
        throw new Error("kernel refused");
      },
    });
    const { captured } = notices();
    const failed = await commandRegistry.dispatch("test.boom");
    expect(failed.outcome).toBe("failed");
    expect(failed.error).toContain("kernel refused");
    expect(captured.at(-1)?.kind).toBe("error");
  });

  it("returns missing for an unknown id without throwing", async () => {
    const result = await commandRegistry.dispatch("does.not.exist");
    expect(result.outcome).toBe("missing");
  });
});

describe("CommandRegistry · search and recents", () => {
  it("ranks exact alias above keyword prefix and drops non-matches", () => {
    const registry = new CommandRegistry({ skipValidation: true, storage: null });
    registry.register([
      {
        id: "test.exact",
        titleKey: "model.union",
        category: "model",
        aliases: ["bool"],
      },
      {
        id: "test.keyword",
        titleKey: "model.subtract",
        category: "model",
        keywords: ["boolean-op"],
      },
      {
        id: "test.unrelated",
        titleKey: "model.mirror",
        category: "model",
      },
    ]);

    const hits = registry.search("bool");
    expect(hits.map((hit) => hit.command.id)).toEqual(["test.exact", "test.keyword"]);
    expect(hits[0].matchKind).toBe("alias-exact");
    expect(hits[1].matchKind).toBe("keyword-prefix");
  });

  it("persists recent use and restores it on the next registry instance", () => {
    const storage = createMemoryStorage();
    const first = new CommandRegistry({ skipValidation: true, storage });
    first.register([
      { id: "test.a", titleKey: "model.box", category: "model" },
      { id: "test.b", titleKey: "model.shell", category: "model" },
    ]);
    first.markRecent("test.a");
    first.markRecent("test.b");
    expect(first.recent(5).map((command) => command.id)).toEqual(["test.b", "test.a"]);
    expect(JSON.parse(storage.getItem(RECENT_STORAGE_KEY) ?? "[]")).toEqual(["test.b", "test.a"]);

    const second = new CommandRegistry({ skipValidation: true, storage });
    second.register([
      { id: "test.a", titleKey: "model.box", category: "model" },
      { id: "test.b", titleKey: "model.shell", category: "model" },
    ]);
    expect(second.recent(5).map((command) => command.id)).toEqual(["test.b", "test.a"]);
  });

  it("resolves every keymap binding against the catalog", () => {
    expect(() => commandRegistry.assertBindingsResolve()).not.toThrow();
  });
});
