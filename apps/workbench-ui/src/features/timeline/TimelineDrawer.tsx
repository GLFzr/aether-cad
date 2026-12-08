/**
 * AETHER-CAD · WP-G4 · TimelineDrawer (bottom dock)
 * ============================================================================
 * A Fusion-style history playback strip:
 *
 *   expanded (88px):  step chips + ◀ ▶ ▶︎ + speed + progress + n/N + export
 *   collapsed (22px): a single track bar showing progress and n/N
 *
 * Behaviour:
 *  - playback is driven by `usePlaybackLoop` (one rAF loop, not setInterval),
 *  - Space / ← / → / Home / End are handled **once**, on `window`, with guards
 *    for editable fields and for buttons (Space must not double-fire a focused
 *    button),
 *  - the export button is honestly disabled — there is no per-step export
 *    channel in the current HTTP surface (see labels.ts).
 *
 * The drawer owns presentation only; the store keeps `activeStepIndex` and
 * `growthProgress`, which the viewport consumes for its growth animation.
 */
import { useEffect } from "react";
import { ChevronUp, History } from "lucide-react";

import { cn } from "../../components/primitives";
import { useCadStore } from "../../store/cadStore";
import {
  TIMELINE_HEIGHT_COLLAPSED,
  TIMELINE_HEIGHT_EXPANDED,
  useTimelineStore,
} from "../../store/timelineStore";
import { TIMELINE_COPY } from "./labels";
import { PlaybackControls } from "./PlaybackControls";
import { TimelineTrack } from "./TimelineTrack";
import { usePlaybackLoop } from "./usePlaybackLoop";

/** Props for {@link TimelineDrawer}. */
export interface TimelineDrawerProps {
  readonly className?: string;
  /**
   * Render as the **body of the G1 bottom dock slot** instead of as a
   * stand-alone drawer: no 88px section, no collapse control (the shell's
   * `layout/TimelineDrawer` owns chrome + `useUiStore.bottomCollapsed`), one
   * compact row. Register through `TimelineSlotPanel` / `registerPanel`.
   */
  readonly embedded?: boolean;
}

function isEditableTarget(target: EventTarget | null): boolean {
  const element = target as HTMLElement | null;
  if (!element || typeof element.closest !== "function") return false;
  return Boolean(
    element.closest(
      'input, textarea, select, [contenteditable="true"], [role="textbox"], [role="spinbutton"]'
    )
  );
}

function isInteractiveTarget(target: EventTarget | null): boolean {
  const element = target as HTMLElement | null;
  if (!element || typeof element.closest !== "function") return false;
  return Boolean(element.closest('button, a, [role="button"], [role="radio"], [role="slider"]'));
}

/** Bottom timeline drawer + collapsed track strip. */
export function TimelineDrawer({ className, embedded = false }: TimelineDrawerProps) {
  usePlaybackLoop();

  const steps = useCadStore((state) => state.steps);
  const activeStepIndex = useCadStore((state) => state.activeStepIndex);
  const isPlaying = useCadStore((state) => state.isPlaying);
  const playbackSpeed = useCadStore((state) => state.playbackSpeed);
  const growthProgress = useCadStore((state) => state.growthProgress);
  const pendingBackendSync = useCadStore((state) => state.pendingBackendSync);

  const collapsed = useTimelineStore((state) => state.collapsed);
  const setCollapsed = useTimelineStore((state) => state.setCollapsed);

  // Global playback/step keys. One handler owns them; see the header notes.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      if (isEditableTarget(event.target)) return;

      const state = useCadStore.getState();
      const lastIndex = Math.max(0, state.steps.length - 1);

      switch (event.key) {
        case " ":
        case "Spacebar": {
          // A focused button already activates on Space; do not double-handle.
          if (isInteractiveTarget(event.target)) return;
          if (state.steps.length === 0) return;
          event.preventDefault();
          state.togglePlayback();
          return;
        }
        case "Home":
          if (state.steps.length === 0) return;
          event.preventDefault();
          state.setActiveStepIndex(0);
          return;
        case "End":
          if (state.steps.length === 0) return;
          event.preventDefault();
          state.setActiveStepIndex(lastIndex);
          return;
        case "ArrowLeft":
          if (state.steps.length === 0) return;
          event.preventDefault();
          state.setActiveStepIndex(Math.min(lastIndex, Math.max(0, state.activeStepIndex - 1)));
          return;
        case "ArrowRight":
          if (state.steps.length === 0) return;
          event.preventDefault();
          state.setActiveStepIndex(Math.min(lastIndex, state.activeStepIndex + 1));
          return;
        default:
          return;
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  if (embedded) {
    // G1 dock-slot body: single row, shell owns title/collapse/height.
    return (
      <div
        data-testid="timeline-slot-panel"
        data-embedded="true"
        className={cn("flex h-full min-h-0 w-full items-center gap-1 px-1", className)}
      >
        <TimelineTrack
          steps={steps}
          activeStepIndex={activeStepIndex}
          onSelect={(index) => useCadStore.getState().setActiveStepIndex(index)}
        />
        <PlaybackControls
          isPlaying={isPlaying}
          onTogglePlay={() => useCadStore.getState().togglePlayback()}
          onPrev={() =>
            useCadStore.getState().setActiveStepIndex(Math.max(0, activeStepIndex - 1))
          }
          onNext={() =>
            useCadStore
              .getState()
              .setActiveStepIndex(Math.min(steps.length - 1, activeStepIndex + 1))
          }
          speed={playbackSpeed}
          onSpeedChange={(speed) => useCadStore.getState().setPlaybackSpeed(speed)}
          progress={growthProgress}
          onProgressChange={(progress) => useCadStore.getState().setGrowthProgress(progress)}
          activeIndex={activeStepIndex}
          stepCount={steps.length}
          compact
          className="h-full shrink-0"
        />
      </div>
    );
  }

  if (collapsed) {
    const safeIndex = Math.min(activeStepIndex, Math.max(0, steps.length - 1));
    return (
      <button
        type="button"
        data-testid="timeline-collapsed-bar"
        data-collapsed="true"
        aria-label={TIMELINE_COPY.expand}
        aria-expanded={false}
        title={TIMELINE_COPY.honestNote}
        onClick={() => setCollapsed(false)}
        style={{ height: TIMELINE_HEIGHT_COLLAPSED }}
        className={cn(
          "flex w-full shrink-0 items-center gap-2 border-t border-separator bg-surface-1 px-2 text-left",
          "hover:bg-fill-hover focus-visible:outline-none",
          className
        )}
      >
        <ChevronUp className="h-3 w-3 shrink-0 text-ink-3" aria-hidden="true" />
        <span className="shrink-0 text-caption2 text-ink-2">{TIMELINE_COPY.title}</span>
        <span className="relative h-1 min-w-0 flex-1 overflow-hidden rounded-full bg-fill-press">
          <span
            className="absolute inset-y-0 left-0 rounded-full bg-accent/70"
            style={{ width: `${Math.round(growthProgress * 100)}%` }}
          />
        </span>
        <span className="shrink-0 font-mono text-caption2 tabular-nums text-ink-3">
          {steps.length === 0 ? "0/0" : `${safeIndex + 1}/${steps.length}`}
        </span>
      </button>
    );
  }

  return (
    <section
      data-testid="timeline-drawer"
      data-collapsed="false"
      aria-label={TIMELINE_COPY.title}
      style={{ height: TIMELINE_HEIGHT_EXPANDED }}
      className={cn(
        "flex shrink-0 flex-col border-t border-separator bg-surface-1",
        className
      )}
    >
      <div className="flex h-9 min-h-0 items-center gap-1 px-1">
        <span
          className="flex shrink-0 items-center gap-1 pl-1 text-caption font-medium text-ink-2"
          title={`${TIMELINE_COPY.subtitle} · ${TIMELINE_COPY.honestNote}`}
        >
          <History className="h-3 w-3 text-ink-3" aria-hidden="true" />
          {TIMELINE_COPY.title}
        </span>
        <TimelineTrack
          steps={steps}
          activeStepIndex={activeStepIndex}
          onSelect={(index) => useCadStore.getState().setActiveStepIndex(index)}
        />
        {pendingBackendSync ? (
          <span
            data-testid="timeline-pending"
            className="shrink-0 rounded-chip bg-status-orange/15 px-1 text-caption2 text-status-orange"
          >
            {TIMELINE_COPY.pendingSyncShort}
          </span>
        ) : null}
      </div>

      <PlaybackControls
        isPlaying={isPlaying}
        onTogglePlay={() => useCadStore.getState().togglePlayback()}
        onPrev={() =>
          useCadStore.getState().setActiveStepIndex(Math.max(0, activeStepIndex - 1))
        }
        onNext={() =>
          useCadStore
            .getState()
            .setActiveStepIndex(Math.min(steps.length - 1, activeStepIndex + 1))
        }
        speed={playbackSpeed}
        onSpeedChange={(speed) => useCadStore.getState().setPlaybackSpeed(speed)}
        progress={growthProgress}
        onProgressChange={(progress) => useCadStore.getState().setGrowthProgress(progress)}
        activeIndex={activeStepIndex}
        stepCount={steps.length}
        onCollapse={() => setCollapsed(true)}
        className="h-9 shrink-0"
      />
    </section>
  );
}
