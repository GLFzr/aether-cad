/**
 * AETHER-CAD · Command registry (WP-G2)
 * ============================================================================
 * The single authority for command registration, search, honest state
 * resolution and dispatch. Every entry point — menu bar, command bar, ⌘K
 * palette, viewport line editor, shortcuts — goes through `dispatch(id)` so the
 * three-state honesty rule cannot be bypassed by a caller:
 *
 *   live      → runs `execute()`, errors are caught and reported
 *   pending   → NOT executed; the missing wiring is explained (toast)
 *   disabled  → NOT executed; the context reason is explained (toast)
 *
 * A command descriptor is validated at registration:
 *  - `enabled === false` requires `disabledReasonKey` (G0 contract rule),
 *  - `requires` requires `pendingReason` (G2 honesty rule),
 *  - `available` requires `unavailableReason` (same rule, contextual flavour),
 *  - ids are unique (re-registering the same id *replaces* it — used by tests
 *    and by WPs that refine a catalog entry).
 *
 * Recent use is persisted to `localStorage["aether.commands.recent"]`
 * (best-effort: private mode / disabled storage degrades to session-only).
 */
import { useSyncExternalStore } from "react";
import type {
  Command,
  CommandSearchHit,
  CommandState,
  CommandStateKind,
  DispatchOptions,
  DispatchResult,
  ResolveStateOptions,
} from "./types";
import { commandText } from "./messages";
import { notifyCommand } from "./feedback";
import { subscribeCommandHost } from "./host";
import { assertKeymapValid, KEYMAP, primaryChord } from "../shortcuts/keys";
import { CATALOG_COMMANDS } from "./catalog";
import { orderCatalog, recentCommands, searchCommands, type SearchOptions } from "./search";

/** localStorage key for the recent-command list. */
export const RECENT_STORAGE_KEY = "aether.commands.recent";

/** Max number of ids kept in the persisted recent list. */
export const RECENT_LIMIT = 12;

/** Options for {@link CommandRegistry}. */
export interface CommandRegistryOptions {
  readonly initial?: readonly Command[];
  /**
   * Storage override. `undefined` uses `globalThis.localStorage` when present;
   * `null` disables persistence (tests, SSR, private mode).
   */
  readonly storage?: Storage | null;
  /** Skip the keymap/catalog consistency check (tests that inject bindings). */
  readonly skipValidation?: boolean;
}

function resolveStorage(): Storage | null {
  try {
    if (typeof window === "undefined" || !window.localStorage) return null;
    return window.localStorage;
  } catch {
    return null;
  }
}

/**
 * Validate one descriptor before it can ever be searched or dispatched.
 * Throws with an actionable message — a broken descriptor is a programming
 * error, not a runtime state.
 */
export function validateCommandDescriptor(command: Command): void {
  const problems: string[] = [];
  if (!command.id || command.id.trim().length === 0) problems.push("missing id");
  if (!command.titleKey) problems.push("missing titleKey");
  if (command.enabled === false && !command.disabledReasonKey) {
    problems.push("enabled=false requires disabledReasonKey (G0 honesty rule)");
  }
  if ((command.requires?.length ?? 0) > 0 && !command.pendingReason) {
    problems.push("requires[] requires pendingReason (G2 honesty rule)");
  }
  if (command.available && !command.unavailableReason) {
    problems.push("available() requires unavailableReason (G2 honesty rule)");
  }
  if (command.requires) {
    for (const requirement of command.requires) {
      if (!requirement.wp || !requirement.capability) {
        problems.push("every requirement needs wp + capability");
      }
      if (typeof requirement.isAvailable !== "function") {
        problems.push(`requirement "${requirement.capability}" must provide isAvailable()`);
      }
    }
  }
  if (problems.length > 0) {
    throw new Error(`Invalid command "${command.id}": ${problems.join("; ")}`);
  }
}

/** Minimal metadata about a running dispatch (used for spinners/telemetry). */
export interface CommandExecutionState {
  readonly running: boolean;
}

/** Registry implementation; construct a private one in tests. */
export class CommandRegistry {
  private readonly commands = new Map<string, Command>();
  private readonly listeners = new Set<() => void>();
  private readonly running = new Set<string>();
  private readonly storage: Storage | null;
  private recentIds: string[] = [];
  private version = 0;

  constructor(options: CommandRegistryOptions = {}) {
    this.storage = options.storage === undefined ? resolveStorage() : options.storage;
    this.recentIds = this.readRecent();
    if (options.initial) this.register(options.initial);
    if (!options.skipValidation) {
      this.assertBindingsResolve();
    }
  }

  /* ── registration ────────────────────────────────────────────────────── */

  /** Register one command or an array; replaces same-id entries. */
  register(input: Command | readonly Command[]): void {
    const list = Array.isArray(input) ? input : [input];
    for (const command of list) {
      validateCommandDescriptor(command);
      this.commands.set(command.id, command);
    }
    this.bump();
  }

  /** Look up one command by id. */
  get(id: string): Command | undefined {
    return this.commands.get(id);
  }

  /** All commands (registration order), optionally filtered. */
  list(
    filter: {
      readonly category?: Command["category"];
      readonly group?: Command["group"];
      readonly includeHidden?: boolean;
    } = {}
  ): readonly Command[] {
    const result: Command[] = [];
    for (const command of this.commands.values()) {
      if (!filter.includeHidden && command.hidden) continue;
      if (filter.category && command.category !== filter.category) continue;
      if (filter.group && (command.group ?? command.category) !== filter.group) continue;
      result.push(command);
    }
    return result;
  }

  /** Number of registered commands (including hidden). */
  get size(): number {
    return this.commands.size;
  }

  /* ── honest state ────────────────────────────────────────────────────── */

  /**
   * Resolve the *current* state of a command. Re-evaluated on every call, so a
   * host registration or a store change is reflected immediately (callers
   * re-render through `useCommandVersion()`).
   */
  resolveState(idOrCommand: string | Command, options: ResolveStateOptions = {}): CommandState {
    const command = typeof idOrCommand === "string" ? this.get(idOrCommand) : idOrCommand;
    if (!command) {
      return {
        kind: "disabled",
        reason: commandText("cmd.disabled.generic"),
        statusKind: "absent",
      };
    }
    const shortcut = primaryChord(command.id, options.platform);
    const base: Pick<CommandState, "shortcut"> = shortcut ? { shortcut } : {};

    if (command.enabled === false) {
      return {
        kind: "disabled",
        reason: commandText(command.disabledReasonKey ?? "cmd.disabled.generic"),
        statusKind: command.statusKind ?? "refused",
        ...base,
      };
    }
    for (const requirement of command.requires ?? []) {
      let available = false;
      try {
        available = requirement.isAvailable();
      } catch {
        available = false;
      }
      if (!available) {
        return {
          kind: "pending",
          reason: commandText(command.pendingReason ?? "cmd.state.pending.title"),
          statusKind: command.statusKind ?? "unknown",
          ...base,
        };
      }
    }
    if (command.available) {
      let available = false;
      try {
        available = command.available();
      } catch {
        available = false;
      }
      if (!available) {
        return {
          kind: "disabled",
          reason: commandText(command.unavailableReason ?? "cmd.disabled.generic"),
          statusKind: command.statusKind ?? "refused",
          ...base,
        };
      }
    }
    return { kind: "live", statusKind: "live", ...base };
  }

  /** Convenience: just the state kind. */
  stateOf(idOrCommand: string | Command): CommandStateKind {
    return this.resolveState(idOrCommand).kind;
  }

  /* ── search / recent ─────────────────────────────────────────────────── */

  /** Ranked search; empty query returns the catalog order (recent first). */
  search(query: string, options: SearchOptions = {}): readonly CommandSearchHit[] {
    const resolved: SearchOptions = {
      ...options,
      titleOf: options.titleOf ?? ((command) => commandText(command.titleKey)),
      stateOf: options.stateOf ?? ((command) => this.resolveState(command).kind),
      recentIds: options.recentIds ?? this.recentIds,
    };
    return searchCommands([...this.commands.values()], query, resolved);
  }

  /** Catalog order for an empty palette query. */
  catalogOrder(options: SearchOptions = {}): readonly CommandSearchHit[] {
    return orderCatalog([...this.commands.values()], {
      ...options,
      titleOf: options.titleOf ?? ((command) => commandText(command.titleKey)),
      recentIds: options.recentIds ?? this.recentIds,
    });
  }

  /** Most recent commands (resolved, de-duplicated), newest first. */
  recent(limit = 5): readonly Command[] {
    return recentCommands([...this.commands.values()], this.recentIds, limit);
  }

  /** Raw recent ids (newest first) — used by the palette's "recent 5" group. */
  getRecentIds(): readonly string[] {
    return [...this.recentIds];
  }

  /** Record a successful/attempted use. */
  markRecent(id: string): void {
    if (!this.commands.has(id)) return;
    const next = [id, ...this.recentIds.filter((existing) => existing !== id)].slice(0, RECENT_LIMIT);
    if (next.join("|") === this.recentIds.join("|")) return;
    this.recentIds = next;
    this.writeRecent(next);
    this.bump();
  }

  private readRecent(): string[] {
    if (!this.storage) return [];
    try {
      const raw = this.storage.getItem(RECENT_STORAGE_KEY);
      if (!raw) return [];
      const parsed: unknown = JSON.parse(raw);
      if (!Array.isArray(parsed)) return [];
      return parsed.filter((entry): entry is string => typeof entry === "string").slice(0, RECENT_LIMIT);
    } catch {
      return [];
    }
  }

  private writeRecent(ids: readonly string[]): void {
    if (!this.storage) return;
    try {
      this.storage.setItem(RECENT_STORAGE_KEY, JSON.stringify(ids));
    } catch {
      // Persistence is best-effort; the in-memory list still works.
    }
  }

  /* ── dispatch ────────────────────────────────────────────────────────── */

  /** True while an async command body is running. */
  isRunning(id: string): boolean {
    return this.running.has(id);
  }

  /**
   * Run a command through the honest-state gate. Never throws for a command
   * whose body fails; the failure is reported and returned.
   */
  async dispatch(id: string, options: DispatchOptions = {}): Promise<DispatchResult> {
    const command = this.get(id);
    if (!command) {
      const reason = commandText("cmd.line.unknownCommand", { name: id });
      // Never fail silently: a missing id is an internal wiring bug, so say so
      // instead of doing nothing (G2 review P0-1 residual).
      notifyCommand({ kind: "warning", title: reason, description: `id: ${id}` });
      return { id, outcome: "missing", reason };
    }
    const title = commandText(command.titleKey);
    const state = this.resolveState(command);

    if (state.kind === "pending") {
      const reason = state.reason ?? commandText("cmd.state.pending.title");
      notifyCommand({
        kind: "warning",
        title: commandText("cmd.toast.pending.title"),
        description: commandText("cmd.toast.pending.description", { title, reason }),
      });
      return { id, outcome: "pending", reason };
    }
    if (state.kind === "disabled") {
      const reason = state.reason ?? commandText("cmd.disabled.generic");
      notifyCommand({
        kind: "warning",
        title: commandText("cmd.toast.disabled.title"),
        description: commandText("cmd.toast.disabled.description", { title, reason }),
      });
      return { id, outcome: "disabled", reason };
    }
    if (!command.execute) {
      const message = `Command "${id}" has no execute() body.`;
      notifyCommand({
        kind: "error",
        title: commandText("cmd.toast.failed.title"),
        description: commandText("cmd.toast.failed.description", { title, reason: message }),
      });
      return { id, outcome: "failed", error: message, reason: message };
    }

    this.running.add(id);
    this.bump();
    try {
      // `options.arguments` is passed for future parameterized commands; today's
      // bodies read the store/line-editor state directly.
      void options;
      await command.execute();
      this.markRecent(id);
      return { id, outcome: "executed" };
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      notifyCommand({
        kind: "error",
        title: commandText("cmd.toast.failed.title"),
        description: commandText("cmd.toast.failed.description", { title, reason: message }),
      });
      return { id, outcome: "failed", error: message, reason: message };
    } finally {
      this.running.delete(id);
      this.bump();
    }
  }

  /* ── subscription ────────────────────────────────────────────────────── */

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  getVersion(): number {
    return this.version;
  }

  /** Force a re-render of subscribers (host registration, external state). */
  bump(): void {
    this.version += 1;
    for (const listener of this.listeners) listener();
  }

  /** Drop everything and (optionally) re-register a fresh catalog — tests. */
  reset(commands: readonly Command[] = []): void {
    this.commands.clear();
    this.recentIds = [];
    this.running.clear();
    this.writeRecent([]);
    if (commands.length > 0) this.register(commands);
    this.bump();
  }

  /* ── keymap consistency ──────────────────────────────────────────────── */

  /**
   * Every declared shortcut must point at a registered command; otherwise the
   * help sheet would advertise a key that can only dispatch into the void.
   */
  assertBindingsResolve(): void {
    assertKeymapValid();
    const missing = Object.keys(KEYMAP).filter((commandId) => !this.commands.has(commandId));
    if (missing.length > 0) {
      throw new Error(`Keymap references unknown command ids: ${missing.join(", ")}`);
    }
  }
}

/** The application registry, bootstrapped with the honest catalog. */
export const commandRegistry = new CommandRegistry({ initial: CATALOG_COMMANDS });

// Host registration changes command availability → refresh every subscriber.
subscribeCommandHost(() => {
  commandRegistry.bump();
});

/* ==========================================================================
 * React bindings
 * ========================================================================== */

/** Subscribe to registry changes (registration, recent use, running state). */
export function useCommandVersion(): number {
  return useSyncExternalStore(
    (listener) => commandRegistry.subscribe(listener),
    () => commandRegistry.getVersion(),
    () => commandRegistry.getVersion()
  );
}

/** Subscription for consumers that bring their own registry (tests). */
export function useRegistryVersion(registry: CommandRegistry): number {
  return useSyncExternalStore(
    (listener) => registry.subscribe(listener),
    () => registry.getVersion(),
    () => registry.getVersion()
  );
}

/** Resolved state of one command, re-computed when the registry changes. */
export function useCommandState(id: string): CommandState {
  useCommandVersion();
  return commandRegistry.resolveState(id);
}

/** All visible commands in registration order. */
export function useCommandList(): readonly Command[] {
  useCommandVersion();
  return commandRegistry.list();
}
