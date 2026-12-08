/**
 * AETHER-CAD · Command bar (44px) — WP-G1
 * ============================================================================
 * 03 §2.1 channel C2: one row of 12–16 high-frequency commands (icon + a single
 * letter/⇧-letter cap as a teaching badge). The phase segmented control drives
 * which stage the workbench is in (建模 | 装配 | 检查 | 交付) instead of a
 * context-sensitive ribbon (deliberate deviation, see 03 §2.1 取舍说明).
 *
 * Enabled state is NOT guessed: every button asks the injected `commandBus`
 * through `canRun(id)`. Without a bus all commands are disabled and carry the
 * honest reason "命令层将由 G2 接入" (plan §5.1 #5), exposed as `title` and
 * `data-disabled-reason` so tests and assistive tech can read it.
 *
 * Density and responsive label rules:
 *  - `compact` (default) → 28px buttons, `regular` → 30px (densityMetrics),
 *  - when both side docks are open on a <1280px window the labels drop
 *    (03 §1.4, keeps the row on one line),
 *  - the collapse affordance (⌘⇧T semantics, UI-only state) shrinks the bar to
 *    a 26px icon row; a second click restores 44px with labels.
 * ============================================================================
 */
import { Box, ChevronDown, ChevronUp } from "lucide-react";
import {
  Icon,
  IconButton,
  Kbd,
  SegmentedControl,
  cn,
  type SegmentedOption,
} from "../components/primitives";
import { useT } from "../i18n";
import { useUiStore } from "../store/uiStore";
import {
  SHELL_METRICS,
  densityMetrics,
  shouldUseIconOnlyCommands,
} from "./shellMetrics";
import { useShellViewport } from "./useShellViewport";
import { useShellCommands, type CommandBus } from "./commandBus";
import {
  COMMAND_BAR_COMMANDS,
  commandLabel,
  commandShortcut,
  type ShellCommand,
} from "./shellCommands";
import { useShellText } from "./shellStrings";
import { resolveIcon } from "./iconRegistry";
import type { WorkbenchStage } from "./workbenchStage";

/** Props for {@link CommandBar}. */
export interface CommandBarProps {
  /** Command layer (WP-G2). Absent ⇒ every command is disabled with a reason. */
  readonly commandBus?: CommandBus;
}

/**
 * 44px command row.
 * `data-testid="commandbar"`; each button is `command-<id>` with
 * `data-enabled` / `data-disabled-reason` so the honesty contract is testable.
 */
export function CommandBar({ commandBus }: CommandBarProps) {
  const t = useT();
  const text = useShellText();
  const viewport = useShellViewport();
  const commands = useShellCommands(commandBus);

  const stage = useUiStore((state) => state.stage);
  const setStage = useUiStore((state) => state.setStage);
  const density = useUiStore((state) => state.density);
  const collapsed = useUiStore((state) => state.commandBarCollapsed);
  const toggleCommandBar = useUiStore((state) => state.toggleCommandBar);
  const leftCollapsed = useUiStore((state) => state.leftCollapsed);
  const rightCollapsed = useUiStore((state) => state.rightCollapsed);

  const bothDocksOpen = !leftCollapsed && !rightCollapsed;
  const iconOnly = collapsed || shouldUseIconOnlyCommands(viewport.width, bothDocksOpen);
  const metrics = densityMetrics(density);

  const stageOptions: readonly SegmentedOption<WorkbenchStage>[] = [
    { value: "model", label: text("stage.model") },
    { value: "assemble", label: text("stage.assemble") },
    { value: "inspect", label: text("stage.inspect") },
    { value: "deliver", label: text("stage.deliver") },
  ];

  return (
    <div
      data-testid="commandbar"
      role="toolbar"
      aria-label={text("commandbar.aria")}
      data-stage={stage}
      data-collapsed={collapsed ? "true" : "false"}
      data-icon-only={iconOnly ? "true" : "false"}
      data-density={density}
      style={{ height: collapsed ? SHELL_METRICS.commandBarCollapsedHeight : SHELL_METRICS.commandBarHeight }}
      className="relative z-chrome flex shrink-0 items-center gap-2 border-b border-separator bg-surface-1 px-2"
    >
      <SegmentedControl<WorkbenchStage>
        options={stageOptions}
        value={stage}
        onChange={setStage}
        ariaLabel={text("commandbar.stageAria")}
        size="sm"
      />

      <span aria-hidden="true" className="h-5 w-px shrink-0 bg-separator" />

      <div className="flex min-w-0 flex-1 items-center gap-1 overflow-hidden">
        {COMMAND_BAR_COMMANDS.map((command) => {
          const label = commandLabel(command, t, text);
          const shortcut = commandShortcut(command);
          const availability = commands.availability(command.id);
          const disabled = !availability.enabled;
          const reason = availability.disabledReason ?? text("command.notWired");
          return (
            <button
              key={command.id}
              type="button"
              data-testid={`command-${command.id}`}
              data-enabled={disabled ? "false" : "true"}
              data-disabled-reason={disabled ? reason : undefined}
              aria-label={label}
              aria-disabled={disabled || undefined}
              aria-keyshortcuts={shortcut}
              title={disabled ? `${label} · ${reason}` : shortcut ? `${label} · ${shortcut}` : label}
              disabled={disabled}
              onClick={() => commands.execute(command.id)}
              className={cn(
                "hit-area relative inline-flex shrink-0 items-center justify-center gap-1 rounded-control px-1.5",
                "text-ink-2 transition-colors duration-fast ease-out-apple",
                "hover:bg-fill-hover hover:text-ink active:bg-fill-press",
                // Keep the disabled reason (`title`/`data-disabled-reason`)
                // reachable with the mouse instead of a dead-looking button.
                "disabled:cursor-not-allowed disabled:opacity-40",
                "disabled:hover:bg-transparent disabled:hover:text-ink-2",
                iconOnly ? "w-9 justify-center px-1" : ""
              )}
              style={{ height: metrics.commandButton }}
            >
              <Icon icon={resolveIcon(command.icon) ?? Box} size={16} />
              {!iconOnly ? <span className="text-caption">{label}</span> : null}
              {shortcut ? (
                <Kbd
                  keys={shortcut}
                  className={cn(
                    "pointer-events-none absolute -bottom-1 -right-0.5 h-3 min-w-[12px] px-0.5",
                    "bg-surface-2 text-[9px] leading-none text-ink-3"
                  )}
                />
              ) : null}
            </button>
          );
        })}
      </div>

      <IconButton
        data-testid="commandbar-toggle"
        icon={collapsed ? ChevronDown : ChevronUp}
        size="sm"
        label={collapsed ? text("commandbar.expand") : text("commandbar.collapse")}
        aria-keyshortcuts="Shift+Meta+T"
        aria-expanded={!collapsed}
        onClick={() => toggleCommandBar()}
      />
    </div>
  );
}
