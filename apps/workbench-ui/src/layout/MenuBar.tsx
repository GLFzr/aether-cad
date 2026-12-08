/**
 * AETHER-CAD · Self-drawn menu bar (26px) — WP-G1
 * ============================================================================
 * 03 §2.1 channel C1: the menu bar is where low-frequency / dangerous /
 * one-shot commands live, and the authoritative place to show "undo is
 * unavailable" style state. Seven categories in frozen order (contracts
 * `COMMAND_CATEGORIES`): 文件 编辑 视图 建模 检查 交付 帮助.
 *
 * Implementation notes:
 *  - every category is a G0 `Menu` anchored to a `role="menuitem"` trigger
 *    inside `role="menubar"` (proper ARIA for a desktop menu bar),
 *  - command rows come from the injected `commandBus`; without it they are
 *    DISABLED with `command.notWired` ("命令层将由 G2 接入") as the title,
 *  - a few entries are shell-local (panel visibility, about, language-free):
 *    those mutate `uiStore` / toast and work today,
 *  - keyboard: `Alt` focuses the menu bar, ←/→ move between categories,
 *    `Home`/`End` jump, `Esc` closes an open menu (G0 `Menu` handles the
 *    in-menu keys and returns focus to the trigger).
 * ============================================================================
 */
import { useCallback, useEffect, useRef, useState } from "react";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import {
  AlignJustify,
  Info,
  ListTree,
  SlidersHorizontal,
} from "lucide-react";
import {
  Menu,
  cn,
  useToast,
  type MenuItemDescriptor,
  type MenuTriggerProps,
} from "../components/primitives";
import { useT } from "../i18n";
import { useUiStore } from "../store/uiStore";
import { useShellCommands, type CommandBus } from "./commandBus";
import { resolveIcon } from "./iconRegistry";
import {
  MENU_CATEGORIES,
  MENU_COMMANDS,
  commandIconName,
  commandLabel,
  commandShortcut,
  isLocalShellCommand,
  type ShellCommand,
} from "./shellCommands";
import { useShellText } from "./shellStrings";
import type { CommandCategory } from "../design/contracts";

/** Props for {@link MenuBar}. */
export interface MenuBarProps {
  /** Command layer (WP-G2). Absent ⇒ command rows are disabled with a reason. */
  readonly commandBus?: CommandBus;
}

const CATEGORY_LABEL_KEYS: Readonly<Record<CommandCategory, string>> = {
  file: "menu.file",
  edit: "menu.edit",
  view: "menu.view",
  model: "menu.model",
  inspect: "menu.inspect",
  deliver: "menu.deliver",
  help: "menu.help",
};

/** Is this a real (non-IME) keyboard focus target that Alt must not hijack? */
function isTextEntryTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}

/**
 * Menu strip. Owns which category is open so only one menu is ever visible and
 * ←/→ can move between categories while the bar itself has focus.
 */
export function MenuBar({ commandBus }: MenuBarProps) {
  const t = useT();
  const text = useShellText();
  const { toast } = useToast();
  const commands = useShellCommands(commandBus);
  const barRef = useRef<HTMLDivElement | null>(null);
  const [openCategory, setOpenCategory] = useState<CommandCategory | null>(null);

  const leftCollapsed = useUiStore((state) => state.leftCollapsed);
  const rightCollapsed = useUiStore((state) => state.rightCollapsed);
  const bottomCollapsed = useUiStore((state) => state.bottomCollapsed);
  const toggleDock = useUiStore((state) => state.toggleDock);
  const toggleTimeline = useUiStore((state) => state.toggleTimeline);

  /** Command catalog rows → menu rows (disabled reasons preserved). */
  const commandRows = useCallback(
    (category: CommandCategory): MenuItemDescriptor[] =>
      MENU_COMMANDS[category].map((command: ShellCommand) => {
        const availability = commands.availability(command.id);
        const disabled = !availability.enabled;
        return {
          id: command.id,
          label: commandLabel(command, t, text),
          icon: resolveIcon(commandIconName(command)),
          shortcut: commandShortcut(command),
          disabled,
          disabledReason: disabled ? availability.disabledReason ?? text("command.notWired") : undefined,
          danger: isLocalShellCommand(command) ? undefined : command.dangerous,
          onSelect: () => commands.execute(command.id),
        };
      }),
    [commands, t, text]
  );

  /** Shell-local rows appended after the bus-owned catalog. */
  const localRows = useCallback(
    (category: CommandCategory): MenuItemDescriptor[] => {
      if (category === "view") {
        return [
          {
            id: "shell.panel.left",
            label: text("menu.panelLeft"),
            icon: ListTree,
            checked: !leftCollapsed,
            separatorBefore: true,
            onSelect: () => toggleDock("left"),
          },
          {
            id: "shell.panel.right",
            label: text("menu.panelRight"),
            icon: SlidersHorizontal,
            checked: !rightCollapsed,
            onSelect: () => toggleDock("right"),
          },
          {
            id: "shell.panel.timeline",
            label: text("menu.panelTimeline"),
            icon: AlignJustify,
            checked: !bottomCollapsed,
            onSelect: () => toggleTimeline(),
          },
        ];
      }
      if (category === "help") {
        return [
          {
            id: "shell.about",
            label: t("menu.about"),
            icon: Info,
            separatorBefore: true,
            onSelect: () =>
              toast({ kind: "info", title: t("menu.about"), description: text("about.body") }),
          },
        ];
      }
      return [];
    },
    [text, t, toast, leftCollapsed, rightCollapsed, bottomCollapsed, toggleDock, toggleTimeline]
  );

  const itemsFor = useCallback(
    (category: CommandCategory): MenuItemDescriptor[] => [
      ...commandRows(category),
      ...localRows(category),
    ],
    [commandRows, localRows]
  );

  const triggerButtons = useCallback((): HTMLButtonElement[] => {
    const bar = barRef.current;
    if (!bar) return [];
    return Array.from(bar.querySelectorAll<HTMLButtonElement>("[data-menu-trigger]"));
  }, []);

  const moveCategoryFocus = useCallback(
    (delta: 1 | -1) => {
      const buttons = triggerButtons();
      if (buttons.length === 0) return;
      const active = document.activeElement;
      const index = buttons.findIndex((button) => button === active);
      const nextIndex =
        index < 0
          ? delta === 1
            ? 0
            : buttons.length - 1
          : (index + delta + buttons.length) % buttons.length;
      buttons[nextIndex]?.focus();
    },
    [triggerButtons]
  );

  // Alt focuses the menu bar (03 §1.4 / Rhino "Alt reveals chrome"). AltGr and
  // text-entry fields are excluded so IME/special-character input is untouched.
  useEffect(() => {
    if (typeof window === "undefined") return undefined;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Alt" || event.ctrlKey || event.metaKey || event.shiftKey) return;
      if (isTextEntryTarget(event.target)) return;
      event.preventDefault();
      triggerButtons()[0]?.focus();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [triggerButtons]);

  const onBarKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    const target = event.target as HTMLElement;
    const isTrigger = target.dataset.menuTrigger === "true";
    // While a popup menu is open the G0 Menu primitive owns the arrow keys.
    if (!isTrigger || openCategory !== null) return;
    if (event.key === "ArrowRight") {
      event.preventDefault();
      moveCategoryFocus(1);
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      moveCategoryFocus(-1);
    } else if (event.key === "Home") {
      event.preventDefault();
      triggerButtons()[0]?.focus();
    } else if (event.key === "End") {
      event.preventDefault();
      triggerButtons().at(-1)?.focus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      setOpenCategory(null);
      (document.activeElement as HTMLElement | null)?.blur();
    }
  };

  return (
    <div
      data-testid="menubar"
      role="menubar"
      aria-label={text("menubar.aria")}
      ref={barRef}
      onKeyDown={onBarKeyDown}
      style={{ height: 26 }}
      className="mat-chrome relative z-chrome flex shrink-0 items-center gap-0.5 border-b border-separator px-1"
    >
      {MENU_CATEGORIES.map((category) => {
        const label = t(CATEGORY_LABEL_KEYS[category]);
        return (
          <Menu
            key={category}
            items={itemsFor(category)}
            open={openCategory === category}
            onOpenChange={(open) => setOpenCategory(open ? category : null)}
            ariaLabel={label}
            trigger={(props: MenuTriggerProps) => (
              <button
                {...props}
                type="button"
                role="menuitem"
                data-menu-trigger="true"
                data-testid={`menubar-${category}`}
                className={cn(
                  "inline-flex h-5 items-center rounded-control px-2 text-body",
                  "text-ink-2 transition-colors duration-fast ease-out-apple",
                  "hover:bg-fill-hover hover:text-ink",
                  openCategory === category && "bg-fill text-ink"
                )}
              >
                {label}
              </button>
            )}
          />
        );
      })}
    </div>
  );
}
