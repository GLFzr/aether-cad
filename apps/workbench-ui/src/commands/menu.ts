/**
 * AETHER-CAD · Menu / command-bar adapters (WP-G2)
 * ============================================================================
 * The five command channels all consume the same registry. G1 owns the menu bar
 * and the 44px command bar rendering, so this module provides the glue that
 * converts catalog commands into the frozen primitive shapes:
 *
 *  - `menuItemsForCategory(category)` → `MenuItemDescriptor[]` (closed menu),
 *  - `menuItemsForGroup(group)`       → same, for palette-style submenus,
 *  - `commandBarItems()`              → the 12–16 high-frequency commands with
 *    their resolved state, for `IconButton` + `Tooltip`.
 *
 * Honesty: a pending/disabled command becomes a disabled menu item whose
 * `disabledReason` is the localized reason — the menu shows *why*, it never
 * silently greys out (G0 contract rule).
 */
import type { MenuItemDescriptor } from "../components/primitives";
import type { CommandCategory } from "../design/contracts";
import { commandText } from "./messages";
import { commandRegistry } from "./registry";
import { getCommandBarCommands } from "./catalog";
import type { Command, CommandGroupId, CommandState } from "./types";

/** Build one menu row for a command (resolved state included). */
export function commandMenuItem(command: Command): MenuItemDescriptor {
  const state = commandRegistry.resolveState(command);
  return {
    id: command.id,
    label: commandText(command.titleKey),
    ...(state.shortcut ? { shortcut: state.shortcut } : {}),
    disabled: state.kind !== "live",
    ...(state.reason ? { disabledReason: state.reason } : {}),
    ...(command.dangerous ? { danger: true } : {}),
    onSelect: () => {
      void commandRegistry.dispatch(command.id, { source: "menu" });
    },
  };
}

/** Menu rows for one frozen category (e.g. the "建模" menu). */
export function menuItemsForCategory(category: CommandCategory): readonly MenuItemDescriptor[] {
  return commandRegistry.list({ category }).map(commandMenuItem);
}

/** Menu rows for one display group (e.g. "面板"). */
export function menuItemsForGroup(group: CommandGroupId): readonly MenuItemDescriptor[] {
  return commandRegistry.list({ group }).map(commandMenuItem);
}

/** One command-bar button: command + resolved state + ready-to-render label. */
export interface CommandBarItem {
  readonly command: Command;
  readonly state: CommandState;
  readonly label: string;
  readonly shortcut?: string;
}

/** The high-frequency command bar (03 §1.2: 12–16 tools). */
export function commandBarItems(): readonly CommandBarItem[] {
  return getCommandBarCommands().map((command) => {
    const state = commandRegistry.resolveState(command);
    return {
      command,
      state,
      label: commandText(command.titleKey),
      ...(state.shortcut ? { shortcut: state.shortcut } : {}),
    };
  });
}
