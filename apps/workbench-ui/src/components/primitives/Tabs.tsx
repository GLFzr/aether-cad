/**
 * AETHER-CAD · Tabs
 * ---------------------------------------------------------------------------
 * ARIA tablist with roving tabindex (§3.4 pattern):
 *  - ← / → move between tabs (wrapping), Home / End jump to the ends,
 *  - only the active tab is in the Tab order,
 *  - the panel is rendered by the consumer through `TabPanel` (or their own
 *    pane) so tab content can be a viewport/table without extra wrappers.
 */
import { useId, useRef, type KeyboardEvent, type ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "./Icon";
import { cn } from "./cn";

/** One tab header. */
export interface TabItem {
  readonly id: string;
  readonly label: string;
  readonly icon?: LucideIcon;
  readonly disabled?: boolean;
  /** Optional trailing content (count badge). */
  readonly badge?: ReactNode;
}

/** Props for {@link Tabs}. */
export interface TabsProps {
  readonly items: readonly TabItem[];
  readonly value: string;
  readonly onChange: (id: string) => void;
  /** Accessible name of the tablist (required). */
  readonly ariaLabel: string;
  /**
   * Id namespace shared with {@link TabPanel}. Pass a stable value so the
   * tab's `aria-controls` resolves to the right panel even with several
   * tablists on screen.
   */
  readonly idBase?: string;
  readonly size?: "sm" | "md";
  readonly className?: string;
}

/** Tab strip. Renders no content — pair with {@link TabPanel}. */
export function Tabs({
  items,
  value,
  onChange,
  ariaLabel,
  idBase,
  size = "md",
  className,
}: TabsProps) {
  const generatedId = useId();
  const baseId = idBase ?? generatedId;
  const refs = useRef<Array<HTMLButtonElement | null>>([]);
  const enabled = items
    .map((item, index) => (item.disabled ? -1 : index))
    .filter((index) => index >= 0);

  const focusTab = (index: number) => {
    const item = items[index];
    if (!item || item.disabled) return;
    onChange(item.id);
    refs.current[index]?.focus();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const currentIndex = items.findIndex((item) => item.id === value);
    const position = enabled.indexOf(currentIndex);
    let nextIndex: number | null = null;

    switch (event.key) {
      case "ArrowRight":
        nextIndex = enabled[(position + 1 + enabled.length) % enabled.length] ?? null;
        break;
      case "ArrowLeft":
        nextIndex = enabled[(position - 1 + enabled.length) % enabled.length] ?? null;
        break;
      case "Home":
        nextIndex = enabled[0] ?? null;
        break;
      case "End":
        nextIndex = enabled[enabled.length - 1] ?? null;
        break;
      default:
        return;
    }

    if (nextIndex === null) return;
    event.preventDefault();
    focusTab(nextIndex);
  };

  return (
    <div
      role="tablist"
      aria-label={ariaLabel}
      onKeyDown={onKeyDown}
      className={cn(
        "hairline-b flex shrink-0 items-center gap-0.5 overflow-x-auto px-1",
        size === "sm" ? "h-control" : "h-tab",
        className
      )}
    >
      {items.map((item, index) => {
        const selected = item.id === value;
        return (
          <button
            key={item.id}
            ref={(node) => {
              refs.current[index] = node;
            }}
            id={`${baseId}-tab-${item.id}`}
            type="button"
            role="tab"
            aria-selected={selected}
            aria-controls={`${baseId}-panel-${item.id}`}
            aria-disabled={item.disabled || undefined}
            tabIndex={selected ? 0 : -1}
            disabled={item.disabled}
            onClick={() => onChange(item.id)}
            className={cn(
              "relative inline-flex h-full shrink-0 items-center gap-1.5 rounded-t-control px-4",
              "text-body transition-colors duration-fast ease-out-apple",
              "hover:bg-fill-hover disabled:pointer-events-none disabled:opacity-40",
              selected ? "text-ink" : "text-ink-2",
              selected &&
                "after:absolute after:inset-x-2 after:bottom-0 after:h-0.5 after:rounded-full after:bg-accent"
            )}
          >
            {item.icon ? <Icon icon={item.icon} size={16} /> : null}
            <span className="truncate-line">{item.label}</span>
            {item.badge}
          </button>
        );
      })}
      <span className="sr-only" aria-live="polite">
        {items.find((item) => item.id === value)?.label ?? ""}
      </span>
    </div>
  );
}

/** Props for {@link TabPanel}. */
export interface TabPanelProps {
  readonly id: string;
  readonly activeId: string;
  /** Must equal the `idBase` passed to the matching {@link Tabs}. */
  readonly idBase?: string;
  readonly ariaLabel?: string;
  readonly children: ReactNode;
  readonly className?: string;
}

/**
 * Panel for one tab. Pass the same `idBase` as the matching {@link Tabs} so the
 * tab's `aria-controls` resolves and the panel's `aria-labelledby` points back.
 */
export function TabPanel({ activeId, id, idBase, ariaLabel, children, className }: TabPanelProps) {
  const isActive = activeId === id;
  return (
    <div
      role="tabpanel"
      id={`${idBase ?? "tabs"}-panel-${id}`}
      aria-label={ariaLabel}
      aria-labelledby={idBase ? `${idBase}-tab-${id}` : undefined}
      hidden={!isActive}
      tabIndex={isActive ? 0 : -1}
      className={cn("min-h-0 min-w-0 flex-1 overflow-auto outline-none", className)}
    >
      {children}
    </div>
  );
}
