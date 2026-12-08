/**
 * AETHER-CAD · ToggleButton
 * ---------------------------------------------------------------------------
 * Toolbar / viewport toggle: `aria-pressed` expresses the state (not
 * `aria-checked`; this is a button, not a switch). Selected state is encoded
 * three ways: fill change, accent icon/text colour, and `data-state`.
 */
import type { ButtonHTMLAttributes, ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "./Icon";
import { cn } from "./cn";

/** Props for {@link ToggleButton}. */
export interface ToggleButtonProps
  extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children" | "className" | "onChange"> {
  readonly pressed: boolean;
  readonly onPressedChange: (pressed: boolean) => void;
  /** Visible label or accessible-only label when `iconOnly` is true. */
  readonly label: string;
  readonly icon?: LucideIcon;
  readonly children?: ReactNode;
  readonly iconOnly?: boolean;
  readonly size?: "sm" | "md";
  readonly className?: string;
}

/** A button that keeps a pressed state (toolbar tools, view modes). */
export function ToggleButton({
  pressed,
  onPressedChange,
  label,
  icon,
  children,
  iconOnly = false,
  size = "md",
  className,
  disabled,
  type = "button",
  ...rest
}: ToggleButtonProps) {
  return (
    <button
      {...rest}
      type={type}
      aria-label={iconOnly ? label : rest["aria-label"]}
      aria-pressed={pressed}
      data-state={pressed ? "on" : "off"}
      disabled={disabled}
      onClick={(event) => {
        rest.onClick?.(event);
        if (!event.defaultPrevented) onPressedChange(!pressed);
      }}
      className={cn(
        "hit-area relative inline-flex select-none items-center justify-center gap-1.5 rounded-control",
        "font-ui text-body transition-colors duration-fast ease-out-apple",
        "hover:bg-fill-hover active:bg-fill-press",
        "disabled:pointer-events-none disabled:opacity-40",
        size === "sm" ? "h-control-sm px-1.5 text-caption" : "h-control px-2",
        pressed ? "bg-fill-press text-accent" : "bg-transparent text-ink-2",
        iconOnly ? "w-control px-0" : "",
        className
      )}
    >
      {icon ? <Icon icon={icon} size={16} /> : null}
      {iconOnly ? <span className="sr-only">{label}</span> : (children ?? label)}
    </button>
  );
}
