/**
 * AETHER-CAD · Shell command catalog (WP-G1)
 * ============================================================================
 * Interim catalog for the menu bar and the 14 high-frequency command buttons.
 *
 * Relationship to WP-G2:
 *   - G2 owns the real registry (`src/commands/**`) and injects a `CommandBus`.
 *   - This catalog only declares **ids, labels, icons and teaching shortcuts**
 *     so the shell can render disabled-with-reason commands until G2 lands.
 *   - Ids are chosen to match the future registry; they are listed in the WP-G1
 *     REPORT §8 so G2 can adopt them verbatim (or the Lead can remap once).
 *
 * Two label sources:
 *   - `CommandDescriptor.titleKey` for keys that already exist in the frozen
 *     G0 i18n table,
 *   - `LocalShellCommand.labelKey` for terms the frozen i18n lacks
 *     (gear / thread / interference / DFM); those live in shellStrings.ts.
 *
 * Shortcut discipline (03 §2.3): only keys that the researched keymap already
 * assigns are shown; no invented global bindings. File/window shortcuts stay
 * unbound because Chromium `--app` intercepts them (C7).
 * ============================================================================
 */
import type { CommandCategory, CommandDescriptor } from "../design/contracts";
import type { ShellTextKey } from "./shellStrings";

/** A command whose label lives in the shell table (i18n frozen). */
export interface LocalShellCommand {
  readonly id: string;
  readonly category: CommandCategory;
  readonly labelKey: ShellTextKey;
  readonly icon?: string;
  readonly defaultKeys?: readonly string[];
  readonly keywords?: readonly string[];
}

/** Catalog entry: frozen descriptor or shell-local label. */
export type ShellCommand = CommandDescriptor | LocalShellCommand;

/** Narrow a catalog entry to the shell-local variant. */
export function isLocalShellCommand(command: ShellCommand): command is LocalShellCommand {
  return typeof (command as LocalShellCommand).labelKey === "string";
}

const SHORTCUT_SYMBOLS: Readonly<Record<string, string>> = {
  Mod: "⌘",
  Cmd: "⌘",
  Meta: "⌘",
  Ctrl: "⌘",
  Shift: "⇧",
  Alt: "⌥",
};

/**
 * Render one normalized keybinding ("Shift+Mod+Z") as macOS-style caps
 * ("⇧⌘Z"). The window chrome language is macOS (D-050) even on Windows, and
 * the same formatter feeds menu shortcuts and command-bar corner badges.
 */
export function formatShortcut(keys: string | readonly string[] | undefined): string | undefined {
  if (!keys) return undefined;
  const raw = typeof keys === "string" ? keys : keys[0];
  if (!raw) return undefined;
  return raw
    .split("+")
    .map((part) => SHORTCUT_SYMBOLS[part] ?? part)
    .join("");
}

/** Resolve a catalog entry's display label (i18n key or shell table). */
export function commandLabel(
  command: ShellCommand,
  translate: (key: string) => string,
  translateShell: (key: ShellTextKey) => string
): string {
  return isLocalShellCommand(command)
    ? translateShell(command.labelKey)
    : translate(command.titleKey);
}

/** Resolve a catalog entry's icon component name (contract string form). */
export function commandIconName(command: ShellCommand): string | undefined {
  return command.icon;
}

/** Resolve a catalog entry's first binding for caps/badges. */
export function commandShortcut(command: ShellCommand): string | undefined {
  return formatShortcut(command.defaultKeys);
}

/**
 * Menu-bar catalog: one list per frozen `CommandCategory`, in menu order.
 * Local shell-owned entries (appearance, panels, language, about) are appended
 * by `MenuBar` because they mutate shell state instead of the command bus.
 */
export const MENU_COMMANDS: Readonly<Record<CommandCategory, readonly ShellCommand[]>> = {
  file: [
    { id: "menu.new", titleKey: "menu.new", category: "file", icon: "FilePlus2" },
    { id: "menu.open", titleKey: "menu.open", category: "file", icon: "FolderOpen" },
    { id: "menu.save", titleKey: "menu.save", category: "file", icon: "Save" },
    { id: "menu.saveAs", titleKey: "menu.saveAs", category: "file" },
    { id: "menu.preferences", titleKey: "menu.preferences", category: "file", icon: "Settings2" },
  ],
  edit: [
    { id: "menu.undo", titleKey: "menu.undo", category: "edit", icon: "Undo2", defaultKeys: ["Mod+Z"] },
    {
      id: "menu.redo",
      titleKey: "menu.redo",
      category: "edit",
      icon: "Redo2",
      defaultKeys: ["Shift+Mod+Z"],
    },
    { id: "menu.cut", titleKey: "menu.cut", category: "edit", icon: "Scissors", defaultKeys: ["Mod+X"] },
    { id: "menu.copy", titleKey: "menu.copy", category: "edit", icon: "Copy", defaultKeys: ["Mod+C"] },
    {
      id: "menu.paste",
      titleKey: "menu.paste",
      category: "edit",
      icon: "ClipboardPaste",
      defaultKeys: ["Mod+V"],
    },
    {
      id: "menu.selectAll",
      titleKey: "menu.selectAll",
      category: "edit",
      defaultKeys: ["Mod+A"],
    },
  ],
  view: [
    { id: "view.fit", titleKey: "view.fit", category: "view", icon: "Maximize2", defaultKeys: ["F"] },
    { id: "view.zoomIn", titleKey: "view.zoomIn", category: "view", icon: "ZoomIn" },
    { id: "view.zoomOut", titleKey: "view.zoomOut", category: "view", icon: "ZoomOut" },
    {
      id: "view.front",
      titleKey: "view.front",
      category: "view",
      defaultKeys: ["1"],
      keywords: ["front", "视图"],
    },
    { id: "view.top", titleKey: "view.top", category: "view", defaultKeys: ["2"] },
    { id: "view.right", titleKey: "view.right", category: "view", defaultKeys: ["3"] },
    {
      id: "view.isometric",
      titleKey: "view.isometric",
      category: "view",
      defaultKeys: ["4"],
    },
    { id: "view.wireframe", titleKey: "view.wireframe", category: "view" },
    { id: "view.section", titleKey: "view.section", category: "view", defaultKeys: ["X"] },
    { id: "view.reset", titleKey: "view.reset", category: "view" },
  ],
  model: [
    { id: "model.sketch", titleKey: "model.sketch", category: "model" },
    { id: "model.extrude", titleKey: "model.extrude", category: "model", icon: "Box" },
    { id: "model.revolve", titleKey: "model.revolve", category: "model" },
    {
      id: "model.boolean",
      titleKey: "model.boolean",
      category: "model",
      icon: "Combine",
      defaultKeys: ["B"],
      keywords: ["bool", "union", "subtract", "intersect"],
    },
    { id: "model.hole", titleKey: "model.hole", category: "model", icon: "CircleDot", defaultKeys: ["H"] },
    {
      id: "model.shell",
      titleKey: "model.shell",
      category: "model",
      icon: "PackageOpen",
      defaultKeys: ["Shift+S"],
    },
    { id: "model.fillet", titleKey: "model.fillet", category: "model", icon: "Radius", defaultKeys: ["R"] },
    {
      id: "model.chamfer",
      titleKey: "model.chamfer",
      category: "model",
      icon: "CornerUpRight",
      defaultKeys: ["C"],
    },
    {
      id: "model.pattern",
      titleKey: "model.pattern",
      category: "model",
      icon: "Grid3X3",
      defaultKeys: ["P"],
    },
    {
      id: "model.mirror",
      titleKey: "model.mirror",
      category: "model",
      icon: "FlipHorizontal2",
      defaultKeys: ["M"],
    },
    {
      id: "model.surface",
      titleKey: "model.surface",
      category: "model",
      icon: "Waves",
      defaultKeys: ["N"],
    },
    { id: "model.gear", labelKey: "label.gear", category: "model", icon: "Cog", defaultKeys: ["Shift+G"] },
    {
      id: "model.thread",
      labelKey: "label.thread",
      category: "model",
      icon: "Spline",
      defaultKeys: ["Shift+T"],
    },
    { id: "model.rebuild", titleKey: "model.rebuild", category: "model", icon: "RefreshCw" },
  ],
  inspect: [
    { id: "inspect.measure", titleKey: "inspect.measure", category: "inspect", icon: "Ruler", defaultKeys: ["Shift+M"] },
    {
      // No badge: ⌘⇧P belongs to the command layer (design table)
      id: "inspect.parameters",
      titleKey: "inspect.parameters",
      category: "inspect",
      icon: "SlidersHorizontal",
    },
    { id: "inspect.mass", titleKey: "inspect.mass", category: "inspect", icon: "Gauge" },
    { id: "inspect.volume", titleKey: "inspect.volume", category: "inspect" },
    { id: "inspect.area", titleKey: "inspect.area", category: "inspect" },
    { id: "inspect.material", titleKey: "inspect.material", category: "inspect" },
    { id: "inspect.tolerance", titleKey: "inspect.tolerance", category: "inspect" },
    {
      id: "inspect.interference",
      labelKey: "label.interference",
      category: "inspect",
      icon: "ScanSearch",
      defaultKeys: ["I"],
    },
    { id: "inspect.dfm", labelKey: "label.dfm", category: "inspect", icon: "Factory", defaultKeys: ["D"] },
  ],
  deliver: [
    { id: "deliver.export", titleKey: "deliver.export", category: "deliver", icon: "FileOutput", defaultKeys: ["E"] },
    { id: "deliver.import", titleKey: "deliver.import", category: "deliver", icon: "FileUp" },
    {
      id: "deliver.drawing",
      titleKey: "deliver.drawing",
      category: "deliver",
      icon: "FileText",
      defaultKeys: ["Shift+E"],
    },
    {
      // No badge: the command layer does not bind ⌘⇧D
      id: "deliver.diagnostics",
      titleKey: "deliver.diagnostics",
      category: "deliver",
      icon: "Activity",
    },
    {
      id: "deliver.capabilities",
      titleKey: "deliver.capabilities",
      category: "deliver",
      icon: "Layers",
    },
  ],
  help: [
    {
      id: "menu.shortcuts",
      titleKey: "menu.shortcuts",
      category: "help",
      icon: "Keyboard",
      keywords: ["keyboard", "快捷键"],
    },
  ],
};

/**
 * The 14 high-frequency commands of the 44px command row (03 §2.1 C2: "12–16
 * 建模/检查命令"). Order is the visual order; badges come from the researched
 * keymap (03 §2.3) and are teaching aids, never hidden bindings.
 */
export const COMMAND_BAR_COMMANDS: readonly ShellCommand[] = [
  MENU_COMMANDS.model.find((command) => command.id === "model.boolean")!,
  MENU_COMMANDS.model.find((command) => command.id === "model.hole")!,
  MENU_COMMANDS.model.find((command) => command.id === "model.shell")!,
  MENU_COMMANDS.model.find((command) => command.id === "model.fillet")!,
  MENU_COMMANDS.model.find((command) => command.id === "model.chamfer")!,
  MENU_COMMANDS.model.find((command) => command.id === "model.pattern")!,
  MENU_COMMANDS.model.find((command) => command.id === "model.mirror")!,
  MENU_COMMANDS.model.find((command) => command.id === "model.surface")!,
  MENU_COMMANDS.model.find((command) => command.id === "model.gear")!,
  MENU_COMMANDS.model.find((command) => command.id === "model.thread")!,
  MENU_COMMANDS.inspect.find((command) => command.id === "inspect.measure")!,
  MENU_COMMANDS.inspect.find((command) => command.id === "inspect.interference")!,
  MENU_COMMANDS.inspect.find((command) => command.id === "inspect.dfm")!,
  MENU_COMMANDS.deliver.find((command) => command.id === "deliver.export")!,
];

/** Menu-bar categories in frozen order (contracts `COMMAND_CATEGORIES`). */
export const MENU_CATEGORIES: readonly CommandCategory[] = [
  "file",
  "edit",
  "view",
  "model",
  "inspect",
  "deliver",
  "help",
];
