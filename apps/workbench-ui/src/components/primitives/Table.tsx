/**
 * AETHER-CAD · Table
 * ---------------------------------------------------------------------------
 * Dense data table for parameters, BOM rows and measurement results (§4.9):
 *  - `<table>` semantics with `scope="col"` headers,
 *  - sortable headers are real buttons inside `<th>` with `aria-sort`,
 *  - numeric columns are right-aligned + `tabular-nums` (a left-aligned number
 *    column is the single most complained-about CAD table defect),
 *  - rows are selectable with the keyboard (Enter/Space) and expose
 *    `data-selected`; the caller owns the selection state,
 *  - row tints use the pre-blended `bg-selection-tint` / `even:bg-fill-zebra`
 *    tokens: the `selection` / `fill` colours already carry their own alpha, so
 *    an alpha modifier (`bg-selection/20`) would be silently dropped by
 *    Tailwind (WP-G0 review P1-2),
 *  - sticky header inside a scroll container,
 *  - empty state is rendered in-place, never as a bare empty table.
 */
import type { ReactNode } from "react";
import { ArrowUpDown, ChevronDown, ChevronUp } from "lucide-react";
import { useT } from "../../i18n";
import { Icon } from "./Icon";
import { cn } from "./cn";

/** Sort direction. */
export type SortDirection = "asc" | "desc";

/** Current sort of a table. */
export interface TableSort {
  readonly columnId: string;
  readonly direction: SortDirection;
}

/** Column definition. */
export interface TableColumn<Row> {
  readonly id: string;
  readonly header: string;
  readonly align?: "left" | "right";
  readonly sortable?: boolean;
  /** Fixed width (px number or CSS string) for `table-fixed` layouts. */
  readonly width?: number | string;
  readonly render: (row: Row, index: number) => ReactNode;
}

/** Props for {@link Table}. */
export interface TableProps<Row> {
  readonly columns: readonly TableColumn<Row>[];
  readonly rows: readonly Row[];
  readonly getRowId: (row: Row) => string;
  readonly ariaLabel: string;
  readonly sort?: TableSort | null;
  readonly onSortChange?: (sort: TableSort) => void;
  readonly selectedRowId?: string | null;
  readonly onRowSelect?: (row: Row) => void;
  readonly emptyState?: ReactNode;
  /** Scroll container height; omit for natural height. */
  readonly maxHeight?: number | string;
  readonly rowHeight?: "compact" | "regular";
  readonly caption?: string;
  readonly className?: string;
}

/** Generic dense table with sortable headers and selectable rows. */
export function Table<Row>({
  columns,
  rows,
  getRowId,
  ariaLabel,
  sort = null,
  onSortChange,
  selectedRowId = null,
  onRowSelect,
  emptyState,
  maxHeight,
  rowHeight = "compact",
  caption,
  className,
}: TableProps<Row>) {
  const t = useT();

  const toggleSort = (column: TableColumn<Row>) => {
    if (!column.sortable || !onSortChange) return;
    const isCurrent = sort?.columnId === column.id;
    const direction: SortDirection = isCurrent && sort?.direction === "asc" ? "desc" : "asc";
    onSortChange({ columnId: column.id, direction });
  };

  return (
    <div
      data-testid="table"
      className={cn("min-h-0 overflow-auto", className)}
      style={maxHeight !== undefined ? { maxHeight } : undefined}
    >
      <table className="w-full table-fixed border-collapse text-num">
        <caption className="sr-only">{caption ?? ariaLabel}</caption>
        <thead className="sticky top-0 z-chrome bg-surface-3">
          <tr>
            {columns.map((column) => {
              const isSorted = sort?.columnId === column.id;
              const ariaSort = column.sortable
                ? isSorted
                  ? sort?.direction === "asc"
                    ? "ascending"
                    : "descending"
                  : "none"
                : undefined;
              return (
                <th
                  key={column.id}
                  scope="col"
                  aria-sort={ariaSort}
                  style={column.width !== undefined ? { width: column.width } : undefined}
                  className={cn(
                    "h-row px-4 text-subhead font-medium text-ink-3",
                    column.align === "right" ? "text-right" : "text-left"
                  )}
                >
                  {column.sortable && onSortChange ? (
                    <button
                      type="button"
                      onClick={() => toggleSort(column)}
                      className={cn(
                        "inline-flex w-full items-center gap-1 rounded-control px-0.5",
                        "text-subhead text-ink-3 hover:text-ink",
                        "focus-visible:outline-2",
                        column.align === "right" && "justify-end"
                      )}
                    >
                      <span className="truncate-line">{column.header}</span>
                      <Icon
                        icon={isSorted ? (sort?.direction === "asc" ? ChevronUp : ChevronDown) : ArrowUpDown}
                        size={16}
                        className={isSorted ? "text-accent" : "text-ink-4"}
                      />
                    </button>
                  ) : (
                    column.header
                  )}
                </th>
              );
            })}
          </tr>
        </thead>

        <tbody>
          {rows.length === 0 ? (
            <tr>
              <td colSpan={Math.max(1, columns.length)} className="p-0">
                {emptyState ?? (
                  <div className="px-4 py-6 text-center text-footnote text-ink-3">
                    {t("table.emptyTitle")}
                  </div>
                )}
              </td>
            </tr>
          ) : (
            rows.map((row, index) => {
              const rowId = getRowId(row);
              const selected = selectedRowId === rowId;
              return (
                <tr
                  key={rowId}
                  data-row-id={rowId}
                  data-selected={selected || undefined}
                  tabIndex={0}
                  onClick={() => onRowSelect?.(row)}
                  onKeyDown={(event) => {
                    if (!onRowSelect) return;
                    if (event.key === "Enter" || event.key === " ") {
                      event.preventDefault();
                      onRowSelect(row);
                    }
                  }}
                  className={cn(
                    "transition-colors duration-fast ease-out-apple",
                    rowHeight === "compact" ? "h-row-compact" : "h-row",
                    selected
                      ? "bg-selection-tint"
                      : "hover:bg-fill-hover even:bg-fill-zebra",
                    onRowSelect && "cursor-default outline-offset-[-1px]"
                  )}
                >
                  {columns.map((column) => (
                    <td
                      key={column.id}
                      className={cn(
                        "truncate-line px-4 text-num text-ink",
                        column.align === "right" && "text-right tabular-nums"
                      )}
                    >
                      {column.render(row, index)}
                    </td>
                  ))}
                </tr>
              );
            })
          )}
        </tbody>
      </table>
    </div>
  );
}
