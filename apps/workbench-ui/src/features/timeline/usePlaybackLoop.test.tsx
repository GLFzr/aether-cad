import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { useCadStore } from "../../store/cadStore";
import { makeTreeSteps } from "../tree/fixtures";
import { advancePlayback, usePlaybackLoop } from "./usePlaybackLoop";

function seedPlaybackStore(overrides: {
  activeStepIndex?: number;
  growthProgress?: number;
  playbackSpeed?: number;
  isPlaying?: boolean;
} = {}): void {
  useCadStore.setState({
    steps: makeTreeSteps(),
    activeStepIndex: overrides.activeStepIndex ?? 0,
    growthProgress: overrides.growthProgress ?? 0,
    playbackSpeed: overrides.playbackSpeed ?? 1,
    isPlaying: overrides.isPlaying ?? true,
    mockMode: false,
    backendStatus: "offline",
  });
}

function PlaybackProbe() {
  usePlaybackLoop();
  return null;
}

afterEach(() => {
  vi.useRealTimers();
});

describe("advancePlayback · pure integrator", () => {
  it("advances growth inside the current step", () => {
    const result = advancePlayback({
      progress: 0.2,
      stepIndex: 0,
      stepCount: 4,
      elapsedMs: 200,
      speed: 1,
    });
    expect(result.progress).toBeCloseTo(0.4, 5);
    expect(result.stepIndex).toBe(0);
    expect(result.wrapped).toBe(false);
  });

  it("advances the step when the growth crosses 1 and carries the remainder", () => {
    const result = advancePlayback({
      progress: 0.9,
      stepIndex: 1,
      stepCount: 4,
      elapsedMs: 200,
      speed: 1,
    });
    expect(result.progress).toBeCloseTo(0.1, 5);
    expect(result.stepIndex).toBe(2);
  });

  it("scales with playback speed", () => {
    const slow = advancePlayback({
      progress: 0,
      stepIndex: 0,
      stepCount: 4,
      elapsedMs: 250,
      speed: 0.5,
    });
    const fast = advancePlayback({
      progress: 0,
      stepIndex: 0,
      stepCount: 4,
      elapsedMs: 250,
      speed: 2,
    });
    expect(slow.progress).toBeCloseTo(0.125, 5);
    expect(fast.progress).toBeCloseTo(0.5, 5);
  });

  it("loops back to the first step after the last one", () => {
    const result = advancePlayback({
      progress: 0.99,
      stepIndex: 2,
      stepCount: 3,
      elapsedMs: 40,
      speed: 1,
    });
    expect(result.stepIndex).toBe(0);
    expect(result.wrapped).toBe(true);
    expect(result.progress).toBeCloseTo(0.03, 5);
  });

  it("is a no-op when there are no steps", () => {
    expect(
      advancePlayback({ progress: 0.5, stepIndex: 2, stepCount: 0, elapsedMs: 100, speed: 1 })
    ).toEqual({ progress: 0, stepIndex: 0, wrapped: false });
  });
});

describe("usePlaybackLoop · rAF driven playback (fake timers)", () => {
  beforeEach(() => {
    vi.useFakeTimers({
      toFake: [
        "setTimeout",
        "clearTimeout",
        "setInterval",
        "clearInterval",
        "requestAnimationFrame",
        "cancelAnimationFrame",
        "performance",
        "Date",
      ],
    });
    seedPlaybackStore();
  });

  const advanceFrames = (count: number) => {
    for (let index = 0; index < count; index += 1) {
      act(() => {
        vi.advanceTimersToNextFrame();
      });
    }
  };

  it("advances growthProgress frame by frame", () => {
    render(<PlaybackProbe />);
    advanceFrames(20);

    expect(useCadStore.getState().growthProgress).toBeGreaterThan(0.2);
    expect(useCadStore.getState().growthProgress).toBeLessThan(1);
    expect(useCadStore.getState().activeStepIndex).toBe(0);
  });

  it("moves to the next step after the growth completes", () => {
    render(<PlaybackProbe />);
    advanceFrames(80);

    const state = useCadStore.getState();
    expect(state.activeStepIndex).toBeGreaterThanOrEqual(1);
    expect(state.growthProgress).toBeLessThan(1);
  });

  it("wraps from the last step back to the first", () => {
    seedPlaybackStore({ activeStepIndex: 2, growthProgress: 0.99 });
    render(<PlaybackProbe />);
    advanceFrames(5);

    expect(useCadStore.getState().activeStepIndex).toBe(0);
  });

  it("does not advance when playback is paused or there are no steps", () => {
    seedPlaybackStore({ isPlaying: false });
    render(<PlaybackProbe />);
    advanceFrames(30);
    expect(useCadStore.getState().growthProgress).toBe(0);

    seedPlaybackStore({ isPlaying: true });
    useCadStore.setState({ steps: [], isPlaying: true });
    render(<PlaybackProbe />);
    advanceFrames(5);
    expect(useCadStore.getState().isPlaying).toBe(false);
  });
});
