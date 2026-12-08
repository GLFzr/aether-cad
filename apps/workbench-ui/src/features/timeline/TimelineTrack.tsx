/**
 * AETHER-CAD · WP-G4 · TimelineTrack
 * ============================================================================
 * Horizontal step track: one chip per snapshot (`① name L3 +100 cm³`).
 *
 * - Clicking a chip = R1 view rollback (`setActiveStepIndex` only).
 * - The active chip is scrolled into view when the step changes.
 * - Arrow/Home/End stepping is owned by the drawer's global handler, so a
 *   focused chip still steps without a second handler firing (single owner).
 */
import { useEffect, useRef } from "react";

import { cn } from "../../components/primitives";
import type { ConstructiveStepSnapshot } from "../../types/contracts";
import { formatVolumeDelta, ordinalLabel, volumeDeltaSign } from "../tree/model";
import { TIMELINE_COPY } from "./labels";

/** Props for {@link TimelineTrack}. */
export interface TimelineTrackProps {
  readonly steps: readonly ConstructiveStepSnapshot[];
  readonly activeStepIndex: number;
  readonly onSelect: (index: number) => void;
  readonly className?: string;
}

const DELTA_TONE: Record<-1 | 0 | 1, string> = {
  "-1": "text-status-red",
  "0": "text-ink-3",
  "1": "text-status-green",
};

/** Snapshot chip row. */
export function TimelineTrack({
  steps,
  activeStepIndex,
  onSelect,
  className,
}: TimelineTrackProps) {
  const activeRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    // Optional call: jsdom has no layout/scrollIntoView, tests assert state only.
    activeRef.current?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [activeStepIndex]);

  if (steps.length === 0) {
    return (
      <div
        data-testid="timeline-steps-track"
        data-empty="true"
        className={cn("flex min-w-0 flex-1 items-center px-1 text-caption2 text-ink-4", className)}
      >
        {TIMELINE_COPY.noSteps}
      </div>
    );
  }

  return (
    <div
      data-testid="timeline-steps-track"
      role="group"
      aria-label={TIMELINE_COPY.trackLabel}
      className={cn(
        "flex min-w-0 flex-1 items-center gap-1 overflow-x-auto overflow-y-hidden px-1",
        className
      )}
    >
      {steps.map((step, index) => {
        const active = index === activeStepIndex;
        const delta = formatVolumeDelta(step.volume_delta_mm3);
        const sign = volumeDeltaSign(step.volume_delta_mm3);
        const line = `L${step.source_span.start_line}`;
        return (
          <button
            key={`${step.step_index}-${index}`}
            ref={active ? activeRef : undefined}
            type="button"
            data-testid="timeline-chip"
            data-step-index={index}
            data-active={active || undefined}
            aria-current={active ? "step" : undefined}
            aria-label={TIMELINE_COPY.stepChipLabel(index, step.feature_name, line, delta)}
            title={`${step.feature_name} · ${step.op_kind} · ${line} · ${delta} · ${step.execution_time_ms.toFixed(1)} ms`}
            onClick={() => onSelect(index)}
            className={cn(
              "flex h-7 shrink-0 items-center gap-1.5 rounded-control-sm border px-1.5",
              "transition-colors duration-fast ease-out-apple",
              active
                ? "border-accent/60 bg-accent/15 text-ink"
                : "border-separator bg-fill-hover text-ink-2 hover:bg-fill-hover"
            )}
          >
            <span className="font-mono text-caption2 text-ink-3">{ordinalLabel(index + 1)}</span>
            <span className="max-w-32 truncate font-mono text-footnote">{step.feature_name}</span>
            <span className="font-mono text-caption2 tabular-nums text-ink-3">{line}</span>
            <span className={cn("font-mono text-caption2 tabular-nums", DELTA_TONE[sign])}>
              {delta}
            </span>
          </button>
        );
      })}
    </div>
  );
}
