/**
 * AETHER-CAD · WP-G4 · TreeToolbar
 * ============================================================================
 * Filter / expand / collapse plus the **honestly disabled** editing actions.
 *
 * Editing a feature means "rewrite the DSL + re-evaluate" (plan §5.1 #3). That
 * transaction layer (G4b) and the backend naming/suppression support are not
 * part of WP-G4, so add / rename / suppress / delete are rendered as disabled
 * controls whose reason is both visible (caption + title) and machine-readable
 * (`aria-disabled` + `title`). No fake edit is ever performed.
 */
import type { RefObject } from "react";
import { EyeOff, Pencil, Plus, Search, Trash2, UnfoldVertical, FoldVertical, X } from "lucide-react";

import { Badge, IconButton, cn } from "../../components/primitives";
import { TREE_COPY } from "./labels";
import type { StepSummary } from "./model";

/** Props for {@link TreeToolbar}. */
export interface TreeToolbarProps {
  readonly filter: string;
  readonly onFilterChange: (value: string) => void;
  readonly onExpandAll: () => void;
  readonly onCollapseAll: () => void;
  readonly summary: StepSummary;
  readonly className?: string;
  /** Ref to the filter input (the G1 title-row button focuses it via filterApi). */
  readonly inputRef?: RefObject<HTMLInputElement | null>;
}

/** Pending editing actions — order is frozen for the acceptance sheet. */
const PENDING_ACTIONS = [
  { id: "add", label: TREE_COPY.addFeature, icon: Plus },
  { id: "rename", label: TREE_COPY.renameFeature, icon: Pencil },
  { id: "suppress", label: TREE_COPY.suppressFeature, icon: EyeOff },
  { id: "delete", label: TREE_COPY.deleteFeature, icon: Trash2 },
] as const;

/** Filter row, view actions and pending (disabled) editing actions. */
export function TreeToolbar({
  filter,
  onFilterChange,
  onExpandAll,
  onCollapseAll,
  summary,
  className,
  inputRef,
}: TreeToolbarProps) {
  return (
    <div
      data-testid="tree-toolbar"
      className={cn("flex flex-col gap-1 border-b border-separator px-1.5 py-1", className)}
    >
      <div className="flex items-center gap-1">
        <label className="relative flex h-control-sm min-w-0 flex-1 items-center gap-1 rounded-control-sm bg-fill px-1.5">
          <Search className="h-3 w-3 shrink-0 text-ink-3" aria-hidden="true" />
          <span className="sr-only">{TREE_COPY.filterLabel}</span>
          <input
            ref={inputRef}
            type="search"
            data-testid="tree-filter"
            aria-label={TREE_COPY.filterLabel}
            placeholder={TREE_COPY.filterPlaceholder}
            value={filter}
            onChange={(event) => onFilterChange(event.target.value)}
            className="h-full min-w-0 flex-1 bg-transparent font-ui text-caption text-ink outline-none placeholder:text-ink-4"
          />
          {filter ? (
            <button
              type="button"
              aria-label={TREE_COPY.clearFilter}
              title={TREE_COPY.clearFilter}
              data-testid="tree-filter-clear"
              onClick={() => onFilterChange("")}
              className="shrink-0 rounded p-0.5 text-ink-3 hover:bg-fill-hover hover:text-ink"
            >
              <X className="h-3 w-3" aria-hidden="true" />
            </button>
          ) : null}
        </label>
        <IconButton
          size="sm"
          label={TREE_COPY.expandAll}
          icon={UnfoldVertical}
          data-testid="tree-expand-all"
          onClick={onExpandAll}
        />
        <IconButton
          size="sm"
          label={TREE_COPY.collapseAll}
          icon={FoldVertical}
          data-testid="tree-collapse-all"
          onClick={onCollapseAll}
        />
      </div>

      <div className="flex items-center gap-1">
        <div className="flex min-w-0 flex-1 items-center gap-1 overflow-hidden">
          <Badge size="sm" variant="neutral" title={TREE_COPY.titleHint}>
            {TREE_COPY.totalCount(summary.total)}
          </Badge>
          {summary.degraded > 0 ? (
            <span data-testid="tree-count-degraded">
              <Badge size="sm" variant="warning">
                {TREE_COPY.degradedCount(summary.degraded)}
              </Badge>
            </span>
          ) : null}
          {summary.unknown > 0 ? (
            <span data-testid="tree-count-unknown">
              <Badge size="sm" variant="neutral">
                {TREE_COPY.unknownCount(summary.unknown)}
              </Badge>
            </span>
          ) : null}
          {summary.nonWatertight > 0 ? (
            <span data-testid="tree-count-nonwatertight">
              <Badge size="sm" variant="danger">
                {TREE_COPY.nonWatertightCount(summary.nonWatertight)}
              </Badge>
            </span>
          ) : null}
        </div>

        <div role="group" aria-label="编辑动作（待接线）" className="flex shrink-0 items-center gap-0.5">
          {PENDING_ACTIONS.map((action) => (
            <IconButton
              key={action.id}
              size="sm"
              label={`${action.label}（${TREE_COPY.pendingActionReason}）`}
              icon={action.icon}
              disabled
              title={TREE_COPY.pendingActionReason}
              data-testid={`tree-action-${action.id}`}
            />
          ))}
        </div>
      </div>

      <p
        data-testid="tree-readonly-note"
        title={TREE_COPY.readOnlyTitle}
        className="truncate text-caption2 text-ink-3"
      >
        {TREE_COPY.readOnlyNote}
      </p>
    </div>
  );
}
