/**
 * AETHER-CAD · IconButton
 * ---------------------------------------------------------------------------
 * Square icon-only button. `label` is a REQUIRED prop (mapped to `aria-label`),
 * so an unlabelled icon button cannot compile — plan §7 G-8 requires 100% of
 * icon buttons to carry an accessible name.
 *
 * Visual size is 22/24/32 while the pointer target is expanded to ≥28px by the
 * `.hit-area` utility (§3.7: hit area ≠ visual height).
 */
import type { ButtonHTMLAttributes } from "react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "./Icon";
import { Spinner } from "./Spinner";
import { cn } from "./cn";

/** Visual weight of an icon button. */
export type IconButtonVariant = "primary" | "secondary" | "ghost" | "destructive";

/** Icon button sizes (visual box; hit area is always ≥28px). */
export type IconButtonSize = "sm" | "md" | "lg";

/** Props for {@link IconButton}. `label` is mandatory (compile-time a11y). */
export interface IconButtonProps
  extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children" | "className" | "aria-label"> {
  /** Accessible name — REQUIRED. Rendered as `aria-label`. */
  readonly label: string;
  readonly icon: LucideIcon;
  readonly variant?: IconButtonVariant;
  readonly size?: IconButtonSize;
  readonly loading?: boolean;
  readonly className?: string;
}

const SIZE_CLASSES: Record<IconButtonSize, string> = {
  sm: "h-control-sm w-control-sm",
  md: "h-control w-control",
  lg: "h-control-lg w-control-lg",
};

const VARIANT_CLASSES: Record<IconButtonVariant, string> = {
  primary: "bg-accent text-accent-fg hover:bg-accent/90 active:bg-accent/80",
  secondary:
    "bg-fill text-ink-2 shadow-control ring-1 ring-inset ring-border hover:bg-fill-hover hover:text-ink active:bg-fill-press",
  ghost:
    "bg-transparent text-ink-2 hover:bg-fill-hover hover:text-ink active:bg-fill-press",
  destructive: "bg-transparent text-status-red hover:bg-status-red/15 active:bg-status-red/25",
};

/** Icon-only button with a mandatory accessible name. */
export function IconButton({
  label,
  icon,
  variant = "ghost",
  size = "md",
  loading = false,
  className,
  disabled,
  type = "button",
  ...rest
}: IconButtonProps) {
  const isDisabled = Boolean(disabled) || loading;

  return (
    <button
      {...rest}
      type={type}
      aria-label={label}
      title={rest.title ?? label}
      disabled={isDisabled}
      aria-busy={loading || undefined}
      className={cn(
        "hit-area relative inline-flex select-none items-center justify-center rounded-control",
        "transition-colors duration-fast ease-out-apple",
        // Keep disabled buttons pointer-addressable: `pointer-events: none` made
        // the honest `title` reason unreachable for mouse users (W9 / A4 P2:
        // dock filter/refresh were disabled with no visible explanation). The
        // cursor + opacity carry the state, and hover/press tints are suppressed
        // so the control still looks inert.
        "disabled:cursor-not-allowed disabled:opacity-40",
        "disabled:hover:bg-transparent disabled:active:bg-transparent",
        SIZE_CLASSES[size],
        VARIANT_CLASSES[variant],
        className
      )}
    >
      {loading ? <Spinner size={size === "lg" ? 20 : 16} /> : <Icon icon={icon} size={size === "lg" ? 20 : 16} />}
    </button>
  );
}
