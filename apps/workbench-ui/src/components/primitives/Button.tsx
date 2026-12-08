/**
 * AETHER-CAD · Button
 * ---------------------------------------------------------------------------
 * Four visual variants × three sizes, four states each (normal / hover /
 * active / disabled) plus focus-visible from the global base layer and a
 * `loading` state that keeps the button's box size (no layout jump).
 *
 * All colours/sizes come from tokens via Tailwind aliases — no hex here.
 */
import type { ButtonHTMLAttributes, ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "./Icon";
import { Spinner } from "./Spinner";
import { cn } from "./cn";

/** Visual weight of a button. */
export type ButtonVariant = "primary" | "secondary" | "ghost" | "destructive";

/** Sizes: sm (22px), md (24px), icon (24×24 square). */
export type ButtonSize = "sm" | "md" | "icon";

/** Props for {@link Button}. */
export interface ButtonProps
  extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children" | "className"> {
  readonly variant?: ButtonVariant;
  readonly size?: ButtonSize;
  /** Optional leading/trailing lucide icon. */
  readonly icon?: LucideIcon;
  readonly iconPosition?: "leading" | "trailing";
  /** Replaces the content with a spinner while keeping the box size. */
  readonly loading?: boolean;
  readonly children?: ReactNode;
  readonly className?: string;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
  primary:
    "bg-accent font-medium text-accent-fg shadow-control hover:bg-accent/90 active:bg-accent/80",
  secondary:
    "bg-fill text-ink shadow-control ring-1 ring-inset ring-border hover:bg-fill-hover active:bg-fill-press",
  ghost:
    "bg-transparent text-ink-2 hover:bg-fill-hover hover:text-ink active:bg-fill-press",
  destructive:
    "bg-status-red font-medium text-white shadow-control hover:bg-status-red/90 active:bg-status-red/80",
};

const SIZE_CLASSES: Record<ButtonSize, string> = {
  sm: "h-control-sm gap-1 rounded-control px-2 text-caption",
  md: "h-control gap-1.5 rounded-control px-2.5 text-body",
  icon: "h-control w-control gap-0 rounded-control p-0",
};

/**
 * The single button primitive.
 *
 * `size="icon"` requires an accessible name; when it is missing we warn in DEV
 * because a button that only contains an SVG is invisible to screen readers
 * (use {@link IconButton} for the type-enforced version).
 */
export function Button({
  variant = "secondary",
  size = "md",
  icon,
  iconPosition = "leading",
  loading = false,
  children,
  className,
  disabled,
  type = "button",
  ...rest
}: ButtonProps) {
  if (import.meta.env.DEV && size === "icon" && !rest["aria-label"] && !children) {
    console.warn("[primitives/Button] size=\"icon\" requires aria-label or children");
  }

  const isDisabled = Boolean(disabled) || loading;
  const iconNode = icon ? <Icon icon={icon} size={size === "sm" ? 16 : 16} /> : null;

  return (
    <button
      {...rest}
      type={type}
      disabled={isDisabled}
      aria-busy={loading || undefined}
      className={cn(
        "relative inline-flex select-none items-center justify-center whitespace-nowrap font-ui",
        "transition-colors duration-fast ease-out-apple",
        // Disabled controls stay pointer-addressable so their `title` reason is
        // reachable (W9 / A1-P2-2; same rule as IconButton).
        "disabled:cursor-not-allowed disabled:opacity-40",
        "disabled:hover:bg-transparent disabled:active:bg-transparent",
        VARIANT_CLASSES[variant],
        SIZE_CLASSES[size],
        className
      )}
    >
      {loading ? (
        <>
          <Spinner size={size === "sm" ? 16 : 16} />
          <span className="sr-only">{children ?? rest["aria-label"] ?? ""}</span>
        </>
      ) : (
        <>
          {iconNode && iconPosition === "leading" ? iconNode : null}
          {children}
          {iconNode && iconPosition === "trailing" ? iconNode : null}
        </>
      )}
    </button>
  );
}
