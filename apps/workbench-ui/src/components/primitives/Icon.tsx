/**
 * AETHER-CAD · Icon wrapper
 * ---------------------------------------------------------------------------
 * §3.7 of the design report: lucide at `strokeWidth = 1.5` with
 * `absoluteStrokeWidth` is the visual equivalent of SF Symbols at 16px.
 * ALWAYS render icons through this component (or a primitive that uses it):
 * raw `<svg>`/character glyphs are forbidden (report §7 #11, plan A11Y-5).
 */
import type { LucideIcon } from "lucide-react";
import { cn } from "./cn";

/** Only the three icon sizes allowed by the design system. */
export const ICON_SIZES = {
  16: 16,
  20: 20,
  24: 24,
} as const;

/** Icon size token: 16 (rows/menus), 20 (panel titles), 24 (empty states). */
export type IconSize = keyof typeof ICON_SIZES;

/** Props for the shared icon wrapper. */
export interface IconProps {
  /** lucide-react component. */
  readonly icon: LucideIcon;
  /** Token size; defaults to 16 (the row/menu size). */
  readonly size?: IconSize;
  /** Stroke width. Defaults to the token value (1.5). */
  readonly strokeWidth?: number;
  readonly className?: string;
  /**
   * Accessible name. Omit for decorative icons: they then become
   * `aria-hidden` so screen readers do not announce them twice.
   */
  readonly label?: string;
}

/**
 * Shared icon renderer. Always scopes colour to `currentColor` so status /
 * selected states can be expressed by the parent's text colour.
 */
export function Icon({
  icon: IconComponent,
  size = 16,
  strokeWidth = 1.5,
  className,
  label,
}: IconProps) {
  return (
    <IconComponent
      size={ICON_SIZES[size]}
      strokeWidth={strokeWidth}
      absoluteStrokeWidth
      className={cn("shrink-0", className)}
      aria-hidden={label ? undefined : true}
      aria-label={label}
      role={label ? "img" : undefined}
      color="currentColor"
    />
  );
}
