/**
 * AETHER-CAD · Badge
 * ---------------------------------------------------------------------------
 * Small non-interactive label. Six semantic variants, all token colours.
 * Badges do NOT carry status semantics — use StatusPill for the four honest
 * states (live / degraded / refused / unknown), which also has shape + text.
 */
import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "./Icon";
import { cn } from "./cn";

/** Badge tone. `danger` is for errors, `warning` for partial/degraded context. */
export type BadgeVariant = "neutral" | "accent" | "success" | "warning" | "danger" | "info";

/** Props for {@link Badge}. */
export interface BadgeProps {
  readonly children: ReactNode;
  readonly variant?: BadgeVariant;
  readonly icon?: LucideIcon;
  readonly size?: "sm" | "md";
  readonly className?: string;
  readonly title?: string;
}

const VARIANT_CLASSES: Record<BadgeVariant, string> = {
  neutral: "bg-fill text-ink-2 ring-separator",
  accent: "bg-accent/15 text-accent ring-accent/30",
  success: "bg-status-green/15 text-status-green ring-status-green/30",
  warning: "bg-status-orange/15 text-status-orange ring-status-orange/30",
  danger: "bg-status-red/15 text-status-red ring-status-red/30",
  info: "bg-status-teal/15 text-status-teal ring-status-teal/30",
};

/** Chip-shaped label for counts, kinds and tags. */
export function Badge({
  children,
  variant = "neutral",
  icon,
  size = "sm",
  className,
  title,
}: BadgeProps) {
  return (
    <span
      title={title}
      data-variant={variant}
      className={cn(
        "inline-flex max-w-full items-center gap-1 whitespace-nowrap rounded-chip font-ui ring-1 ring-inset",
        size === "sm" ? "h-6 px-1.5 text-caption2" : "h-control-xs px-3 text-caption",
        VARIANT_CLASSES[variant],
        className
      )}
    >
      {icon ? <Icon icon={icon} size={size === "sm" ? 16 : 16} /> : null}
      <span className="truncate-line">{children}</span>
    </span>
  );
}
