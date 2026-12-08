/**
 * AETHER-CAD · EmptyState
 * ---------------------------------------------------------------------------
 * "Nothing here yet" block for panels, tables and the viewport. Always explains
 * why the surface is empty and what the user can do next; never a bare icon.
 */
import type { ReactNode } from "react";
import { Box } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "./Icon";
import { cn } from "./cn";

/** Props for {@link EmptyState}. */
export interface EmptyStateProps {
  readonly title: string;
  readonly description?: string;
  readonly icon?: LucideIcon;
  /** Actions (buttons/links) rendered under the description. */
  readonly actions?: ReactNode;
  readonly compact?: boolean;
  readonly className?: string;
}

/** Centred empty placeholder with icon, title, explanation and optional actions. */
export function EmptyState({
  title,
  description,
  icon = Box,
  actions,
  compact = false,
  className,
}: EmptyStateProps) {
  return (
    <div
      data-testid="empty-state"
      className={cn(
        "flex min-h-0 flex-col items-center justify-center gap-2 px-4 text-center",
        compact ? "py-4" : "py-8",
        className
      )}
    >
      <Icon icon={icon} size={compact ? 20 : 24} className="text-ink-4" />
      <p className="text-body-em text-ink-2">{title}</p>
      {description ? <p className="max-w-xs text-footnote text-ink-3">{description}</p> : null}
      {actions ? <div className="mt-1 flex items-center gap-2">{actions}</div> : null}
    </div>
  );
}
