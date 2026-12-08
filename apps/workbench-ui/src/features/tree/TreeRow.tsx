/**
 * AETHER-CAD · WP-G4 · TreeRow
 * ============================================================================
 * One feature-history row (03 §4.2): `② ⬚ shell  L21  −12.4 cm³  12.1 ms  ⚠`.
 *
 * The row is a single `<button>` so pointer and keyboard activation are
 * native. Visual state is exposed through data attributes for tests and for
 * the acceptance sheet (`data-active`, `data-after-rollback`, `data-cursor`,
 * `data-status`), never through colour alone.
 */
import { memo } from "react";

import { Icon, StatusPill, cn } from "../../components/primitives";
import { TREE_COPY } from "./labels";
import type { TreeRowData } from "./model";

/** Props for {@link TreeRow}. */
export interface TreeRowProps {
  readonly row: TreeRowData;
  readonly onActivate: (index: number) => void;
}

const VOLUME_CLASSES: Record<-1 | 0 | 1, string> = {
  "-1": "text-status-red",
  "0": "text-ink-3",
  "1": "text-status-green",
};

/** Single history row. Pure presentation: the panel owns store interaction. */
export const TreeRow = memo(function TreeRow({ row, onActivate }: TreeRowProps) {
  const { step, status } = row;
  const statusLabel = status.detail ? `${status.text}（${status.detail}）` : status.text;
  const titleParts = [
    `${row.ordinalLabel} ${step.feature_name}`,
    row.opLabel,
    `${row.lineText}–L${row.endLine}`,
    `Δ ${row.volumeText}`,
    `${row.executionTimeMs.toFixed(1)} ms`,
    statusLabel,
  ];
  if (!row.watertight) titleParts.push(TREE_COPY.nonWatertight);
  if (row.isAfterRollback) titleParts.push(TREE_COPY.afterRollbackTitle);
  if (row.isCursorLine) titleParts.push(TREE_COPY.cursorLineTitle);

  return (
    <button
      type="button"
      data-testid="tree-row"
      data-step-index={row.index}
      data-active={row.isActive || undefined}
      data-after-rollback={row.isAfterRollback || undefined}
      data-cursor={row.isCursorLine || undefined}
      data-status={status.kind}
      data-watertight={row.watertight || undefined}
      aria-current={row.isActive ? "step" : undefined}
      aria-label={`${row.ordinalLabel} ${step.feature_name} · ${row.opLabel} · ${row.lineText} · ${status.text}`}
      title={titleParts.join(" · ")}
      onClick={() => onActivate(row.index)}
      className={cn(
        "relative flex h-row w-full items-center gap-1.5 rounded-control-sm px-1.5 text-left",
        "transition-colors duration-fast ease-out-apple",
        "hover:bg-fill-hover focus-visible:outline-none",
        row.isActive && "bg-selection-tint ring-1 ring-inset ring-accent/40",
        row.isAfterRollback && !row.isActive && "opacity-55",
        row.isCursorLine && !row.isActive && "bg-fill-hover"
      )}
    >
      {/* Cursor-in-source indicator: shape + colour, not colour alone. */}
      {row.isCursorLine ? (
        <span
          aria-hidden="true"
          className="absolute inset-y-0 left-0 w-0.5 rounded-full bg-status-indigo"
        />
      ) : null}

      <span className="w-4 shrink-0 text-center font-mono text-caption2 text-ink-3">
        {row.ordinalLabel}
      </span>
      <Icon
        icon={row.icon}
        size={16}
        className={cn("shrink-0", row.isActive ? "text-accent" : "text-ink-3")}
      />
      <span
        className={cn(
          "min-w-0 flex-1 truncate font-mono text-footnote",
          row.isActive ? "text-ink" : "text-ink-2"
        )}
      >
        {step.feature_name}
      </span>
      {!row.watertight ? (
        <span
          aria-hidden="true"
          data-testid="tree-row-nonwatertight"
          className="h-1.5 w-1.5 shrink-0 rounded-full bg-status-red"
          title={TREE_COPY.nonWatertightTitle}
        />
      ) : null}
      <span className="w-7 shrink-0 text-right font-mono text-caption2 tabular-nums text-ink-3">
        {row.lineText}
      </span>
      <span
        className={cn(
          "w-[72px] shrink-0 text-right font-mono text-num tabular-nums",
          VOLUME_CLASSES[row.volumeSign]
        )}
      >
        {row.volumeText}
      </span>
      <StatusPill
        compact
        status={status.kind}
        text={status.text}
        detail={status.detail}
        className="shrink-0"
      />
    </button>
  );
});
