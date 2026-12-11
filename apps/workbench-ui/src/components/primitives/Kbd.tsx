/**
 * AETHER-CAD · Kbd
 * ---------------------------------------------------------------------------
 * Renders keyboard shortcut glyphs. Two flavours:
 *  - `keys="⌘K"`   → one cap (already formatted by the caller/registry),
 *  - `keys={["⌘","K"]}` → one cap per token, for shortcut help tables.
 *
 * The shortcut's semantic value is carried by `aria-keyshortcuts` on the
 * control (Tooltip does this), so Kbd itself stays plain text and is readable
 * by screen readers in the shortcuts dialog.
 */
import { cn } from "./cn";

/** Props for the keyboard-cap primitive. */
export interface KbdProps {
  /** Single combo string or one entry per cap. */
  readonly keys: string | readonly string[];
  readonly className?: string;
}

/** Visual keyboard cap (`.text-caption2`, fill background, control radius). */
export function Kbd({ keys, className }: KbdProps) {
  const caps = typeof keys === "string" ? [keys] : keys;
  if (caps.length === 0) return null;

  return (
    <span className={cn("inline-flex items-center gap-0.5 align-middle", className)}>
      {caps.map((cap, index) => (
        <kbd
          key={`${cap}-${index}`}
          className={cn(
            "inline-flex h-3.5 min-w-3.5 items-center justify-center rounded px-1.5",
            "bg-fill font-mono text-caption2 leading-none text-ink-2",
            "border border-separator"
          )}
        >
          {cap}
        </kbd>
      ))}
    </span>
  );
}
