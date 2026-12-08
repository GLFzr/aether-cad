/**
 * AETHER-CAD · WP-G4 · rAF playback loop
 * ============================================================================
 * Replaces the legacy `setInterval(40ms)` driver (audit PERF-4). One request
 * per displayed frame, elapsed-time based (so speed changes and dropped frames
 * cannot stretch or skip the animation), with a hard clamp on the frame delta
 * so a background tab cannot teleport through the timeline when it resumes.
 *
 * Honest semantics: this animates the **snapshots the kernel already returned**
 * (`growthProgress` 0→1 inside one step, then advance the viewed step and loop).
 * It is not a backend 4D build playback — the drawer labels it accordingly.
 */
import { useEffect } from "react";

import { useCadStore } from "../../store/cadStore";

/** Time to grow one snapshot 0→1 at 1× (ms). */
export const PLAYBACK_STEP_MS = 1000;

/** Frame-delta clamp (ms): a resumed/background tab must not skip steps. */
export const PLAYBACK_MAX_FRAME_MS = 200;

/** Speeds offered by the segmented control (plan §C: 0.5/1/1.5/2×). */
export const PLAYBACK_SPEEDS = [0.5, 1, 1.5, 2] as const;

/** One playback step result. */
export interface PlaybackAdvance {
  readonly progress: number;
  readonly stepIndex: number;
  /** True when the loop wrapped from the last step back to the first. */
  readonly wrapped: boolean;
}

/** Pure playback integrator (exported so it is unit-testable without rAF). */
export function advancePlayback(state: {
  readonly progress: number;
  readonly stepIndex: number;
  readonly stepCount: number;
  readonly elapsedMs: number;
  readonly speed: number;
}): PlaybackAdvance {
  const stepCount = Math.max(0, Math.trunc(state.stepCount));
  if (stepCount === 0) return { progress: 0, stepIndex: 0, wrapped: false };

  const speed = Number.isFinite(state.speed) && state.speed > 0 ? state.speed : 1;
  const duration = PLAYBACK_STEP_MS / speed;
  const elapsed = Number.isFinite(state.elapsedMs) ? Math.max(0, state.elapsedMs) : 0;
  let progress = (Number.isFinite(state.progress) ? Math.max(0, state.progress) : 0) + elapsed / duration;
  let stepIndex = Math.min(stepCount - 1, Math.max(0, Math.trunc(state.stepIndex)));
  let wrapped = false;

  while (progress >= 1) {
    progress -= 1;
    if (stepIndex + 1 < stepCount) stepIndex += 1;
    else {
      stepIndex = 0;
      wrapped = true;
    }
  }

  return { progress, stepIndex, wrapped };
}

/**
 * Drive `growthProgress` / `activeStepIndex` from a single rAF loop while
 * `cadStore.isPlaying` is true. Mounted once by the timeline drawer.
 */
export function usePlaybackLoop(): void {
  const isPlaying = useCadStore((state) => state.isPlaying);

  useEffect(() => {
    if (!isPlaying) return;
    const initial = useCadStore.getState();
    if (initial.steps.length === 0) {
      // Nothing to animate: never leave the UI in a fake "playing" state.
      initial.togglePlayback();
      return;
    }

    let frame = 0;
    let lastTimestamp = 0;

    const tick = (timestamp: number) => {
      const state = useCadStore.getState();
      if (!state.isPlaying) return;
      if (lastTimestamp === 0) lastTimestamp = timestamp;
      const elapsed = Math.max(0, Math.min(PLAYBACK_MAX_FRAME_MS, timestamp - lastTimestamp));
      lastTimestamp = timestamp;

      if (elapsed > 0) {
        const next = advancePlayback({
          progress: state.growthProgress,
          stepIndex: state.activeStepIndex,
          stepCount: state.steps.length,
          elapsedMs: elapsed,
          speed: state.playbackSpeed,
        });
        if (next.progress !== state.growthProgress) state.setGrowthProgress(next.progress);
        if (next.stepIndex !== state.activeStepIndex) state.setActiveStepIndex(next.stepIndex);
      }

      frame = requestAnimationFrame(tick);
    };

    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [isPlaying]);
}
