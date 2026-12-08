/**
 * AETHER-CAD · Shell command-bus adapter (WP-G2 → WP-G1 seam)
 * ============================================================================
 * WP-G1 froze the injection seam in `layout/commandBus.ts`:
 *
 *   interface CommandBus {
 *     run(commandId: string): void | Promise<void>;
 *     canRun?(commandId: string): { enabled: boolean; disabledReason?: string };
 *     subscribe?(listener): () => void;
 *   }
 *
 * and its interim shell catalog (`layout/shellCommands.ts`) declares ids such as
 * `menu.open`, `view.isometric`, `model.surface`, `deliver.export` that were
 * "chosen to match the future registry" before G2 existed. This module is the
 * single translation point:
 *
 *  - `SHELL_COMMAND_ALIASES` maps every shell id that has a real G2 command onto
 *    its canonical id (the shell file never changes),
 *  - ids without a G2 implementation resolve to `enabled: false` with the honest
 *    "not in the G2 catalog" reason (never a silent no-op),
 *  - `availabilityFor` reuses `registry.resolveState`, so pending commands show
 *    their missing-wiring reason in menus too.
 *
 * Lead integration (one line in the shell root):
 *
 *   import { commandBus } from "./commands/shellBus";
 *   <AppShell commandBus={commandBus} />
 */
import type { CommandAvailability, CommandBus } from "../layout/commandBus";
import { commandRegistry, type CommandRegistry } from "./registry";
import { commandText } from "./messages";

/**
 * WP-G1 interim ids → canonical G2 ids. Only ids whose capability really exists
 * are listed; anything absent is reported as "not in the G2 catalog".
 */
export const SHELL_COMMAND_ALIASES: Readonly<Record<string, string>> = {
  /* file */
  "menu.open": "file.open",
  "menu.save": "file.saveCopy",
  "menu.saveAs": "file.saveCopy",
  "menu.preferences": "settings.preferences",
  /* edit */
  "menu.undo": "edit.undo",
  "menu.redo": "edit.redo",
  /* help / palette */
  "menu.shortcuts": "help.shortcuts",
  "command.palette.open": "help.palette",
  "menu.about": "help.about",
  /* view */
  "view.isometric": "view.iso",
  "view.wireframe": "view.display.wire",
  "view.section": "view.section.toggle",
  /* model */
  "model.surface": "model.nurbs",
  /* inspect */
  "inspect.mass": "inspect.massProperties",
  "inspect.volume": "inspect.massProperties",
  "inspect.area": "inspect.massProperties",
  /* deliver */
  "deliver.export": "deliver.export.stp",
};

/** Translate one shell id to the canonical G2 command id. */
export function resolveShellCommandId(shellId: string): string {
  return SHELL_COMMAND_ALIASES[shellId] ?? shellId;
}

/**
 * Availability for one shell id, with a mandatory reason when disabled.
 * Pending commands are disabled *and* explain the missing wiring.
 */
export function commandAvailabilityFor(
  shellId: string,
  registry: CommandRegistry = commandRegistry
): CommandAvailability {
  const commandId = resolveShellCommandId(shellId);
  const command = registry.get(commandId);
  if (!command) {
    return {
      enabled: false,
      disabledReason: commandText("cmd.shell.unmapped", { id: shellId }),
    };
  }
  const state = registry.resolveState(command);
  if (state.kind === "live") return { enabled: true };
  return {
    enabled: false,
    disabledReason: state.reason ?? commandText("cmd.state.disabled.title"),
  };
}

/** Build a `CommandBus` bound to a registry (defaults to the app registry). */
export function createCommandBus(registry: CommandRegistry = commandRegistry): CommandBus {
  return {
    run: (shellId: string) => {
      void registry.dispatch(resolveShellCommandId(shellId), { source: "menu" });
    },
    canRun: (shellId: string) => commandAvailabilityFor(shellId, registry),
    subscribe: (listener: () => void) => registry.subscribe(listener),
  };
}

/** Ready-to-inject bus for the shell. */
export const commandBus: CommandBus = createCommandBus();
