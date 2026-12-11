/**
 * AETHER-CAD · WP-G4 · PlaybackControls
 * ============================================================================
 * Transport for the snapshot replay: ◀ / ▶ / ▶︎, speed 0.5–2×, growth slider,
 * `n/N` counter and the (honestly pending) per-step export.
 *
 * The play button and the export button both carry their honesty caveats in
 * accessible names + titles, not only in colour or tooltips:
 *  - playback is a UI animation over returned snapshots, not backend 4D,
 *  - per-step export has no real backend channel yet (see `labels.ts`).
 */
import type { CSSProperties } from "react";
import {
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Download,
  Pause,
  Play,
} from "lucide-react";

import { Button, IconButton, SegmentedControl, cn } from "../../components/primitives";
import { PLAYBACK_SPEEDS } from "./usePlaybackLoop";
import { TIMELINE_COPY } from "./labels";

/** Props for {@link PlaybackControls}. */
export interface PlaybackControlsProps {
  readonly isPlaying: boolean;
  readonly onTogglePlay: () => void;
  readonly onPrev: () => void;
  readonly onNext: () => void;
  readonly speed: number;
  readonly onSpeedChange: (speed: number) => void;
  readonly progress: number;
  readonly onProgressChange: (progress: number) => void;
  readonly activeIndex: number;
  readonly stepCount: number;
  readonly onCollapse?: () => void;
  /** Single-row variant used inside the G1 dock slot (shell owns collapse). */
  readonly compact?: boolean;
  readonly className?: string;
}

const SPEED_OPTIONS = PLAYBACK_SPEEDS.map((speed) => ({
  value: String(speed),
  label: TIMELINE_COPY.speedLabel(speed),
  title: `${TIMELINE_COPY.speed} ${speed}×`,
}));

/** Bottom-drawer transport row. */
export function PlaybackControls({
  isPlaying,
  onTogglePlay,
  onPrev,
  onNext,
  speed,
  onSpeedChange,
  progress,
  onProgressChange,
  activeIndex,
  stepCount,
  onCollapse,
  compact = false,
  className,
}: PlaybackControlsProps) {
  const hasSteps = stepCount > 0;
  return (
    <div
      data-testid="timeline-controls"
      className={cn("flex min-w-0 items-center gap-1.5 px-1", className)}
    >
      <div className="flex shrink-0 items-center gap-0.5" role="group" aria-label="回放控制">
        <IconButton
          size="sm"
          label={TIMELINE_COPY.prevStep}
          icon={ChevronLeft}
          disabled={!hasSteps || activeIndex <= 0}
          onClick={onPrev}
          data-testid="timeline-prev"
        />
        <IconButton
          size="sm"
          label={isPlaying ? TIMELINE_COPY.pause : TIMELINE_COPY.play}
          icon={isPlaying ? Pause : Play}
          variant={isPlaying ? "primary" : "secondary"}
          disabled={!hasSteps}
          onClick={onTogglePlay}
          data-testid="timeline-play"
          title={`${isPlaying ? TIMELINE_COPY.pause : TIMELINE_COPY.play} — ${TIMELINE_COPY.honestTitle}`}
        />
        <IconButton
          size="sm"
          label={TIMELINE_COPY.nextStep}
          icon={ChevronRight}
          disabled={!hasSteps || activeIndex >= stepCount - 1}
          onClick={onNext}
          data-testid="timeline-next"
        />
      </div>

      <span
        data-testid="timeline-count"
        className="shrink-0 font-mono text-caption2 tabular-nums text-ink-2"
      >
        {TIMELINE_COPY.stepLabel(Math.min(activeIndex, Math.max(0, stepCount - 1)), stepCount)}
      </span>

      {compact ? null : (
        <span
          data-testid="timeline-honesty-note"
          title={TIMELINE_COPY.honestTitle}
          className="shrink-0 truncate text-caption2 text-status-orange"
        >
          {TIMELINE_COPY.honestNote}
        </span>
      )}

      <div className={cn("flex min-w-0 items-center gap-1.5", compact ? "w-24 shrink-0" : "flex-1")}>
        <input
          type="range"
          data-testid="timeline-playback-progress"
          aria-label={TIMELINE_COPY.progressLabel}
          aria-valuetext={`${Math.round(progress * 100)}%`}
          min={0}
          max={1}
          step={0.01}
          value={progress}
          onChange={(event) => onProgressChange(Number(event.target.value))}
          style={{ "--slider-ratio": String(Math.min(1, Math.max(0, progress))) } as CSSProperties}
          className="slider-macos h-icon min-w-0 flex-1 cursor-pointer"
        />
      </div>

      <SegmentedControl
        size="sm"
        ariaLabel={TIMELINE_COPY.speed}
        options={SPEED_OPTIONS}
        value={String(speed)}
        onChange={(value) => onSpeedChange(Number.parseFloat(value))}
        data-testid="timeline-speed"
      />

      <span
        data-testid="timeline-export-step"
        title={TIMELINE_COPY.exportStepPending}
        className="shrink-0"
      >
        <Button
          size="sm"
          variant="ghost"
          icon={Download}
          disabled
          aria-describedby="timeline-export-pending-reason"
          title={TIMELINE_COPY.exportStepPending}
        >
          {compact ? "导出" : TIMELINE_COPY.exportStep}
        </Button>
        <span id="timeline-export-pending-reason" className="sr-only">
          {TIMELINE_COPY.exportStepPending}
        </span>
      </span>

      {onCollapse ? (
        <IconButton
          size="sm"
          label={TIMELINE_COPY.collapse}
          icon={ChevronDown}
          onClick={onCollapse}
          data-testid="timeline-collapse"
        />
      ) : null}
    </div>
  );
}
