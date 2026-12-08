/**
 * AETHER-CAD · Command bus seam (WP-G1 → WP-G2)
 * ============================================================================
 * WP-G1 must not own command execution (that is WP-G2's registry), but the
 * menu bar and command bar need to *render* commands and explain why they are
 * disabled. The seam is therefore an injected object with three capabilities:
 *
 *   run(id)                — execute a command by stable id (sync or async)
 *   canRun?(id)            — availability, with a mandatory reason when false
 *   subscribe?(listener)   — optional change notifications (re-render menus)
 *
 * Defaults when a bus is absent (the G1/G2 gap):
 *   - every command is DISABLED with `command.notWired` ("命令层将由 G2 接入"),
 *   - clicking a palette entry raises an honest toast instead of doing nothing.
 *
 * Frozen for Phase 17: G2 implements this interface and passes it to `<App
 * commandBus={...} />`; later WPs must not change the method signatures.
 * ============================================================================
 */
import { useCallback, useEffect, useReducer } from "react";
import { useToast } from "../components/primitives";
import { useShellText } from "./shellStrings";

/** Availability of one command (honest: a disabled command always has a reason). */
export interface CommandAvailability {
  readonly enabled: boolean;
  /** Required when `enabled` is false (plan §5.1 #5). */
  readonly disabledReason?: string;
}

/** The command layer G2 injects into the shell. */
export interface CommandBus {
  /** Execute one command. Errors are surfaced by the shell as an error toast. */
  readonly run: (commandId: string) => void | Promise<void>;
  /** Optional availability query; absent means "registered and runnable". */
  readonly canRun?: (commandId: string) => CommandAvailability;
  /** Optional change notifications (command registry mutated at runtime). */
  readonly subscribe?: (listener: () => void) => () => void;
}

/** Stable canonical id for the command palette (owned by G2's registry). */
export const COMMAND_PALETTE_OPEN = "command.palette.open";

/** Accessibility of a command surface, derived once per render. */
export interface ShellCommands {
  /** Availability for one command id (never throws). */
  readonly availability: (commandId: string) => CommandAvailability;
  /** Execute one command; explains the G2 gap when no bus is injected. */
  readonly execute: (commandId: string) => void;
}

const DISABLED_WITHOUT_BUS = (reason: string): CommandAvailability => ({
  enabled: false,
  disabledReason: reason,
});

/**
 * Resolve the injected bus + translator into renderable command behaviour.
 *
 * The hook subscribes to `bus.subscribe` when provided so menus re-render when
 * G2's registry changes availability (e.g. after an import registers commands).
 */
export function useShellCommands(bus?: CommandBus): ShellCommands {
  const { toast } = useToast();
  const text = useShellText();
  const [, bump] = useReducer((tick: number) => tick + 1, 0);

  useEffect(() => {
    if (!bus?.subscribe) return undefined;
    return bus.subscribe(bump);
  }, [bus]);

  const availability = useCallback(
    (commandId: string): CommandAvailability => {
      if (!bus) return DISABLED_WITHOUT_BUS(text("command.notWired"));
      if (!bus.canRun) return { enabled: true };
      try {
        return bus.canRun(commandId) ?? { enabled: true };
      } catch {
        // A broken registry must not take the whole menu bar down; the command
        // is presented as unavailable with the generic reason.
        return DISABLED_WITHOUT_BUS(text("command.notWired"));
      }
    },
    [bus, text]
  );

  const execute = useCallback(
    (commandId: string) => {
      if (!bus) {
        toast({
          kind: "info",
          title: text("command.notWired"),
          description: text("command.notWiredHint"),
        });
        return;
      }
      try {
        const result = bus.run(commandId);
        if (result && typeof (result as Promise<void>).catch === "function") {
          (result as Promise<void>).catch((error: unknown) => {
            toast({
              kind: "error",
              title: text("command.failed"),
              description: error instanceof Error ? error.message : String(error),
            });
          });
        }
      } catch (error) {
        toast({
          kind: "error",
          title: text("command.failed"),
          description: error instanceof Error ? error.message : String(error),
        });
      }
    },
    [bus, text, toast]
  );

  return { availability, execute };
}
