/**
 * AETHER-CAD · Command feedback channel (WP-G2)
 * ============================================================================
 * Commands are plain functions: they cannot call a React toast hook. The
 * command layer therefore exposes a tiny notifier that `CommandLayer` binds to
 * `useToast()` once mounted. When nothing is mounted (unit tests, or a host
 * that forgot to mount `<CommandLayer/>`) notifications are dropped — they are
 * never faked.
 *
 * Honesty rule: `registry.dispatch()` routes every `pending` / `disabled` /
 * `failed` outcome through here so the user always sees the reason instead of a
 * silent no-op.
 */
import type { ToastKind } from "../design/contracts";

/** One notification requested by the command layer. */
export interface CommandNotice {
  readonly kind: ToastKind;
  /** Localized title. */
  readonly title: string;
  /** Localized explanation (the honest reason). */
  readonly description?: string;
  /** 0 disables auto-dismiss. */
  readonly durationMs?: number;
}

/** Sink bound by `CommandLayer` (or a test double). */
export type CommandNotifier = (notice: CommandNotice) => void;

let notifier: CommandNotifier | null = null;

/** Bind/unbind the notification sink. Returns the previous sink for restore. */
export function setCommandNotifier(next: CommandNotifier | null): CommandNotifier | null {
  const previous = notifier;
  notifier = next;
  return previous;
}

/** Emit a notice (no-op when nothing is mounted — never throws). */
export function notifyCommand(notice: CommandNotice): void {
  notifier?.(notice);
}

/** True when a sink is mounted (used by tests to assert wiring). */
export function hasCommandNotifier(): boolean {
  return notifier !== null;
}
