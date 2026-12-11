/**
 * AETHER-CAD · Panel
 * ---------------------------------------------------------------------------
 * The ONLY panel chrome in the workbench: exactly one title row (icon + title +
 * right-aligned actions), one body, optional footer. 03 §1.5 requires a single
 * header row per dock — no nested "title + subtitle" bars, no card stacks.
 *
 * Material follows the two-layer model:
 *  - `chrome`  (default) opaque `surface-1`: content layer (inspector, tables),
 *  - `regular` glass: functional layer (sidebar over the viewport) — only the
 *    shell may choose this, and it counts against the blur budget,
 *  - `none`: the caller owns the background (e.g. inside a dialog).
 */
import { useId, type ReactNode } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useT } from "../../i18n";
import { Icon } from "./Icon";
import { IconButton } from "./IconButton";
import { cn } from "./cn";

/** Background material of a panel (see two-layer model). */
export type PanelMaterial = "chrome" | "regular" | "none";

/** Props for {@link Panel}. */
export interface PanelProps {
  readonly title: string;
  /** Optional title-row icon. */
  readonly icon?: LucideIcon;
  /** Right side of the title row (buttons, status pill, filter). */
  readonly actions?: ReactNode;
  readonly children: ReactNode;
  readonly footer?: ReactNode;
  readonly material?: PanelMaterial;
  /** Body padding: 12px token by default; false for edge-to-edge tables. */
  readonly padded?: boolean;
  /** Controlled collapse (only rendered when `collapsible`). */
  readonly collapsible?: boolean;
  readonly collapsed?: boolean;
  readonly onCollapsedChange?: (collapsed: boolean) => void;
  /** Explicit heading id; auto-generated when omitted. */
  readonly titleId?: string;
  readonly className?: string;
  readonly bodyClassName?: string;
}

const MATERIAL_CLASSES: Record<PanelMaterial, string> = {
  chrome: "mat-chrome",
  regular: "mat-regular",
  none: "",
};

/**
 * Dock panel with a single title row.
 * `aria-labelledby` ties the section to its heading; collapse is exposed with
 * `aria-expanded` on a labelled icon button.
 */
export function Panel({
  title,
  icon,
  actions,
  children,
  footer,
  material = "chrome",
  padded = true,
  collapsible = false,
  collapsed = false,
  onCollapsedChange,
  titleId,
  className,
  bodyClassName,
}: PanelProps) {
  const t = useT();
  const autoId = useId();
  const headingId = titleId ?? `panel-title-${autoId}`;
  const bodyId = `${headingId}-body`;
  const collapseLabel = collapsed ? t("panel.expand") : t("panel.collapse");

  return (
    <section
      data-testid="panel"
      data-material={material}
      aria-labelledby={headingId}
      className={cn(
        "flex min-h-0 min-w-0 flex-col overflow-hidden",
        MATERIAL_CLASSES[material],
        className
      )}
    >
      <header className="hairline-b flex h-panel shrink-0 items-center gap-1.5 px-4">
        {collapsible ? (
          <IconButton
            icon={collapsed ? ChevronRight : ChevronDown}
            label={collapseLabel}
            size="sm"
            variant="ghost"
            aria-expanded={!collapsed}
            aria-controls={bodyId}
            onClick={() => onCollapsedChange?.(!collapsed)}
            className="-ml-1"
          />
        ) : icon ? (
          <Icon icon={icon} size={16} className="text-ink-3" />
        ) : null}

        <h2 id={headingId} className="min-w-0 flex-1 truncate-line text-headline text-ink">
          {title}
        </h2>

        {actions ? <div className="flex shrink-0 items-center gap-1">{actions}</div> : null}
      </header>

      {!collapsed ? (
        <div
          id={bodyId}
          role="region"
          aria-labelledby={headingId}
          className={cn(
            "min-h-0 flex-1 overflow-auto",
            padded ? "p-5" : "",
            bodyClassName
          )}
        >
          {children}
        </div>
      ) : null}

      {footer && !collapsed ? (
        <footer className="hairline-t flex h-row shrink-0 items-center px-4 text-caption text-ink-3">
          {footer}
        </footer>
      ) : null}
    </section>
  );
}
