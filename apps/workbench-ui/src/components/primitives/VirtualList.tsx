/**
 * AETHER-CAD · VirtualList
 * ---------------------------------------------------------------------------
 * Windowed list for feature trees / history / diagnostics (§4.6 note: >5k rows
 * must virtualise). Fixed-height rows only — that is what makes the window
 * arithmetic O(1) and deterministic.
 *
 * The viewport height is a REQUIRED prop rather than a measurement: jsdom and
 * hidden panels have no layout, and a measured 0 would render nothing. Callers
 * (panels) know their row height and pass the available height.
 *
 * Accessibility: `role="list"` + `role="listitem"` with `aria-setsize` and
 * `aria-posinset` describing the FULL list even though only a window exists.
 */
import { useEffect, useState, type ReactNode } from "react";
import { cn } from "./cn";

/** Props for {@link VirtualList}. */
export interface VirtualListProps<Item> {
  readonly items: readonly Item[];
  /** Fixed row height in px. */
  readonly rowHeight: number;
  /** Visible viewport height in px (required: see note above). */
  readonly height: number;
  readonly renderRow: (item: Item, index: number) => ReactNode;
  readonly getKey: (item: Item, index: number) => string;
  /** Extra rows rendered above/below the window (default 2). */
  readonly overscan?: number;
  readonly ariaLabel?: string;
  readonly emptyState?: ReactNode;
  readonly className?: string;
  /** Notified when the rendered window changes (for lazy data loading). */
  readonly onRangeChange?: (range: { start: number; end: number }) => void;
}

/** Fixed-row-height virtual list. */
export function VirtualList<Item>({
  items,
  rowHeight,
  height,
  renderRow,
  getKey,
  overscan = 2,
  ariaLabel,
  emptyState,
  className,
  onRangeChange,
}: VirtualListProps<Item>) {
  const [scrollTop, setScrollTop] = useState(0);

  const total = items.length;
  const visibleCount = Math.max(1, Math.ceil(height / rowHeight));
  const start = Math.max(0, Math.floor(scrollTop / rowHeight) - overscan);
  const end = Math.min(total, start + visibleCount + overscan * 2);
  const rendered = items.slice(start, end);

  useEffect(() => {
    onRangeChange?.({ start, end });
  }, [start, end, onRangeChange]);

  return (
    <div
      data-testid="virtual-list"
      data-visible-count={rendered.length}
      role="list"
      aria-label={ariaLabel}
      aria-setsize={total}
      className={cn("min-h-0 overflow-auto", className)}
      style={{ height }}
      onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
    >
      {total === 0 ? (
        emptyState ?? <div className="p-5 text-center text-footnote text-ink-3">—</div>
      ) : (
        <div className="relative w-full" style={{ height: total * rowHeight }}>
          {rendered.map((item, offset) => {
            const index = start + offset;
            return (
              <div
                key={getKey(item, index)}
                role="listitem"
                aria-setsize={total}
                aria-posinset={index + 1}
                data-virtual-row={index}
                className="absolute inset-x-0"
                style={{ top: index * rowHeight, height: rowHeight }}
              >
                {renderRow(item, index)}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
