/**
 * AETHER-CAD · Global shortcut engine (WP-G2)
 * ============================================================================
 * One window-level `keydown` listener installed by `<CommandLayer/>`. It maps a
 * live keyboard event to a declarative binding (`shortcuts/keys.ts`) and routes
 * it through `commandRegistry.dispatch(id)`, so a shortcut can never do more
 * than the command panel would do — including the honest pending/disabled toast.
 *
 * ── Rules (03 §2.3 / plan §5.1) ─────────────────────────────────────────────
 * 1. **Typing guard**: inside `input` / `textarea` / `select` / `contenteditable`
 *    no shortcut fires. Two deliberate exceptions:
 *      - `⌘K` / `Ctrl+K` still opens the command palette (macOS behaviour),
 *      - `Escape` is never bound here, so it reaches the focused component
 *        (palette close, line-editor clear, dialog close) untouched.
 * 2. **Scopes** (suppression, highest first):
 *      - `modal`  — any overlay open: only `allowInModal` bindings fire (⌘K, F1),
 *      - `line-editor` — the viewport command line owns single-key input:
 *        `viewport`-scoped bindings are suppressed,
 *      - otherwise `global`.
 * 3. **Reserved chords** never resolve (`findKeyBinding` refuses them), so the
 *    engine cannot swallow a key the window layer needs.
 * 4. IME composition (`event.isComposing` / keyCode 229) is ignored.
 */
import { useEffect } from "react";
import { commandRegistry } from "../commands/registry";
import {
  findKeyBinding,
  type KeyBinding,
  type ShortcutPlatform,
  type ShortcutScope,
} from "./keys";

/* ==========================================================================
 * Scopes
 * ========================================================================== */

const activeScopes = new Map<ShortcutScope, number>();

/** Activate a scope; returns the matching deactivate function (idempotent). */
export function pushShortcutScope(scope: ShortcutScope): () => void {
  activeScopes.set(scope, (activeScopes.get(scope) ?? 0) + 1);
  let released = false;
  return () => {
    if (released) return;
    released = true;
    const next = (activeScopes.get(scope) ?? 1) - 1;
    if (next <= 0) activeScopes.delete(scope);
    else activeScopes.set(scope, next);
  };
}

/** True while at least one holder activated the scope. */
export function isShortcutScopeActive(scope: ShortcutScope): boolean {
  return (activeScopes.get(scope) ?? 0) > 0;
}

/** Reset all scopes (tests / shell teardown). */
export function resetShortcutScopes(): void {
  activeScopes.clear();
}

/** React hook: keep a scope active while `active` is true. */
export function useShortcutScope(scope: ShortcutScope, active: boolean): void {
  useEffect(() => {
    if (!active) return;
    const release = pushShortcutScope(scope);
    return release;
  }, [scope, active]);
}

/* ==========================================================================
 * Typing guard
 * ========================================================================== */

const NON_TEXT_INPUT_TYPES = new Set([
  "button",
  "checkbox",
  "color",
  "file",
  "image",
  "radio",
  "range",
  "reset",
  "submit",
]);

/**
 * True when the event target accepts text input. Covers `input` (except
 * non-text types), `textarea`, `select` and any `contenteditable` ancestor.
 */
export function isTextEntryTarget(target: EventTarget | null): boolean {
  if (!target || typeof Element === "undefined" || !(target instanceof Element)) return false;
  const element = target as HTMLElement;
  const tag = element.tagName.toLowerCase();
  if (tag === "textarea" || tag === "select") return true;
  if (tag === "input") {
    const type = (element as HTMLInputElement).type?.toLowerCase() ?? "text";
    return !NON_TEXT_INPUT_TYPES.has(type);
  }
  const editable = element.closest("[contenteditable]");
  if (editable) {
    const value = editable.getAttribute("contenteditable");
    return value !== "false";
  }
  return false;
}

/* ==========================================================================
 * Event handling
 * ========================================================================== */

/** Options for {@link handleShortcutEvent} (tests inject the registry). */
export interface ShortcutHandlerOptions {
  readonly platform?: ShortcutPlatform;
  /** Override for tests; defaults to the application registry. */
  readonly dispatch?: (commandId: string) => void | Promise<unknown>;
}

/** Narrow subset of a keyboard event the engine reads. */
export interface ShortcutKeyEvent {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
  readonly target: EventTarget | null;
  defaultPrevented?: boolean;
  isComposing?: boolean;
  keyCode?: number;
  preventDefault?: () => void;
  stopPropagation?: () => void;
}

function scopeAllows(binding: KeyBinding): boolean {
  if (isShortcutScopeActive("modal") && binding.allowInModal !== true) return false;
  if (isShortcutScopeActive("line-editor") && binding.scope === "viewport") return false;
  return true;
}

/**
 * Handle one keyboard event. Returns true when a command was dispatched
 * (the caller has already called `preventDefault`).
 *
 * Exported separately from the hook so the whole decision table is unit-testable
 * without mounting React.
 */
export function handleShortcutEvent(
  event: ShortcutKeyEvent,
  options: ShortcutHandlerOptions = {}
): boolean {
  if (event.defaultPrevented) return false;
  if (event.isComposing || event.keyCode === 229) return false;
  // A reserved or unbound chord resolves to null; reserved chords can never fire.
  const binding = findKeyBinding(event, options.platform);
  if (!binding) return false;
  if (!scopeAllows(binding)) return false;
  if (isTextEntryTarget(event.target) && binding.allowInTextEntry !== true) return false;

  event.preventDefault?.();
  const dispatch = options.dispatch ?? ((commandId: string) => commandRegistry.dispatch(commandId, { source: "shortcut" }));
  void dispatch(binding.commandId);
  return true;
}

/* ==========================================================================
 * Hook
 * ========================================================================== */

/** Options for {@link useShortcuts}. */
export interface UseShortcutsOptions {
  /** Disable the global listener (e.g. while a native modal owns the page). */
  readonly enabled?: boolean;
}

/**
 * Install the global shortcut listener while mounted.
 * Mount it once, inside `<CommandLayer/>`.
 */
export function useShortcuts({ enabled = true }: UseShortcutsOptions = {}): void {
  useEffect(() => {
    if (!enabled) return;
    const listener = (event: KeyboardEvent) => {
      handleShortcutEvent(event);
    };
    window.addEventListener("keydown", listener);
    return () => {
      window.removeEventListener("keydown", listener);
    };
  }, [enabled]);
}
