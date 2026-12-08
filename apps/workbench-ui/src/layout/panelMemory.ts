/**
 * AETHER-CAD · Layout memory (WP-G1)
 * ============================================================================
 * Persistence for the window skeleton, stored under ONE localStorage key:
 *
 *   key   : `aether.ui.layout`
 *   fields: stage, density, left/right dock widths, timeline height,
 *           collapsed flags (left / right / timeline / command bar)
 *
 * Contract notes (plan §5 WP-G1, 03 §1.4 "记忆" column):
 *  - The shell alone reads/writes this key; G0 primitives never persist.
 *  - Every read is defensive: corrupt JSON, missing fields, wrong types and
 *    out-of-range numbers fall back to `DEFAULT_LAYOUT_MEMORY` field-by-field.
 *  - Widths are clamped by `clampDockWidth` (absolute bounds here; the
 *    responsive vw clamp is applied at render time by AppShell).
 *  - `storage` is injectable so tests can use a stub without touching jsdom.
 * ============================================================================
 */
import type { Density } from "../design/contracts";
import { DENSITIES } from "../design/contracts";
import { LAYOUT_MEMORY_VERSION } from "./layoutConstants";
import { SHELL_METRICS, clampDockWidth } from "./shellMetrics";
import { WORKBENCH_STAGES, type WorkbenchStage } from "./workbenchStage";

export { WORKBENCH_STAGES };
export type { WorkbenchStage };

/** The single localStorage key owned by the shell (plan §5 WP-G1). */
export const LAYOUT_STORAGE_KEY = "aether.ui.layout";

/** Bottom drawer bounds: track 22 … 240 (default 88, expanded 200). */
const BOTTOM_MIN = SHELL_METRICS.timelineTrackHeight;
const BOTTOM_MAX = 240;

/** Everything the shell remembers between launches. */
export interface LayoutMemory {
  readonly version: typeof LAYOUT_MEMORY_VERSION;
  /** Work phase: 建模 / 装配 / 检查 / 交付. */
  readonly stage: WorkbenchStage;
  readonly density: Density;
  readonly leftWidth: number;
  readonly rightWidth: number;
  readonly bottomHeight: number;
  readonly leftCollapsed: boolean;
  readonly rightCollapsed: boolean;
  readonly bottomCollapsed: boolean;
  readonly commandBarCollapsed: boolean;
}

/** Fresh-profile layout (1440-class window, both docks open, timeline at 88). */
export const DEFAULT_LAYOUT_MEMORY: LayoutMemory = {
  version: LAYOUT_MEMORY_VERSION,
  stage: "model",
  density: "compact",
  leftWidth: SHELL_METRICS.leftDock.defaultWidth,
  rightWidth: SHELL_METRICS.rightDock.defaultWidth,
  bottomHeight: SHELL_METRICS.timelineHeight,
  leftCollapsed: false,
  rightCollapsed: false,
  bottomCollapsed: false,
  commandBarCollapsed: false,
};

/** Minimal storage surface (`window.localStorage` satisfies it). */
export interface LayoutStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** Resolve `window.localStorage` defensively (privacy mode / SSR / jsdom). */
export function defaultLayoutStorage(): LayoutStorage | null {
  try {
    if (typeof window === "undefined") return null;
    return window.localStorage ?? null;
  } catch {
    return null;
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isStage(value: unknown): value is WorkbenchStage {
  return typeof value === "string" && (WORKBENCH_STAGES as readonly string[]).includes(value);
}

function isDensity(value: unknown): value is Density {
  return typeof value === "string" && (DENSITIES as readonly string[]).includes(value);
}

function readBoolean(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}

function readNumber(value: unknown, fallback: number, min: number, max: number): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return fallback;
  return Math.round(Math.min(max, Math.max(min, value)));
}

/**
 * Parse one serialized layout snapshot.
 *
 * Never throws: any malformed input degrades to the defaults field by field so
 * a hand-edited or older storage entry cannot break the window.
 */
export function parseLayoutMemory(raw: string | null | undefined): LayoutMemory {
  const fallback = DEFAULT_LAYOUT_MEMORY;
  if (!raw) return fallback;
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return fallback;
  }
  if (!isRecord(parsed)) return fallback;

  return {
    version: LAYOUT_MEMORY_VERSION,
    stage: isStage(parsed.stage) ? parsed.stage : fallback.stage,
    density: isDensity(parsed.density) ? parsed.density : fallback.density,
    leftWidth: clampDockWidth(
      "left",
      readNumber(parsed.leftWidth, fallback.leftWidth, SHELL_METRICS.leftDock.minWidth, SHELL_METRICS.leftDock.maxWidth)
    ),
    rightWidth: clampDockWidth(
      "right",
      readNumber(
        parsed.rightWidth,
        fallback.rightWidth,
        SHELL_METRICS.rightDock.minWidth,
        SHELL_METRICS.rightDock.maxWidth
      )
    ),
    bottomHeight: readNumber(parsed.bottomHeight, fallback.bottomHeight, BOTTOM_MIN, BOTTOM_MAX),
    leftCollapsed: readBoolean(parsed.leftCollapsed, fallback.leftCollapsed),
    rightCollapsed: readBoolean(parsed.rightCollapsed, fallback.rightCollapsed),
    bottomCollapsed: readBoolean(parsed.bottomCollapsed, fallback.bottomCollapsed),
    commandBarCollapsed: readBoolean(parsed.commandBarCollapsed, fallback.commandBarCollapsed),
  };
}

/**
 * Read the remembered layout from storage.
 * A missing entry means "first launch" → defaults (never throws).
 */
export function readLayoutMemory(storage: LayoutStorage | null = defaultLayoutStorage()): LayoutMemory {
  if (!storage) return DEFAULT_LAYOUT_MEMORY;
  try {
    return parseLayoutMemory(storage.getItem(LAYOUT_STORAGE_KEY));
  } catch {
    return DEFAULT_LAYOUT_MEMORY;
  }
}

/** Serialize a layout snapshot (stable field order for readable diffs). */
export function serializeLayoutMemory(memory: LayoutMemory): string {
  return JSON.stringify(memory);
}

/**
 * Persist a layout snapshot. Best effort: storage failures (quota, privacy
 * mode) never throw into the UI — the session keeps working unpersisted.
 */
export function writeLayoutMemory(
  memory: LayoutMemory,
  storage: LayoutStorage | null = defaultLayoutStorage()
): void {
  if (!storage) return;
  try {
    storage.setItem(LAYOUT_STORAGE_KEY, serializeLayoutMemory(memory));
  } catch {
    // Persistence is best-effort; layout still applies for this session.
  }
}

/** Shape accepted by the projection helper (subset of the UI store). */
export interface LayoutMemorySource {
  readonly stage: WorkbenchStage;
  readonly density: Density;
  readonly leftWidth: number;
  readonly rightWidth: number;
  readonly bottomHeight: number;
  readonly leftCollapsed: boolean;
  readonly rightCollapsed: boolean;
  readonly bottomCollapsed: boolean;
  readonly commandBarCollapsed: boolean;
}

/** Project UI-store fields onto the persisted snapshot. */
export function toLayoutMemory(source: LayoutMemorySource): LayoutMemory {
  return {
    version: LAYOUT_MEMORY_VERSION,
    stage: source.stage,
    density: source.density,
    leftWidth: source.leftWidth,
    rightWidth: source.rightWidth,
    bottomHeight: source.bottomHeight,
    leftCollapsed: source.leftCollapsed,
    rightCollapsed: source.rightCollapsed,
    bottomCollapsed: source.bottomCollapsed,
    commandBarCollapsed: source.commandBarCollapsed,
  };
}

/** Structural comparison (used to skip redundant storage writes). */
export function layoutMemoryEquals(a: LayoutMemory, b: LayoutMemory): boolean {
  return (
    a.stage === b.stage &&
    a.density === b.density &&
    a.leftWidth === b.leftWidth &&
    a.rightWidth === b.rightWidth &&
    a.bottomHeight === b.bottomHeight &&
    a.leftCollapsed === b.leftCollapsed &&
    a.rightCollapsed === b.rightCollapsed &&
    a.bottomCollapsed === b.bottomCollapsed &&
    a.commandBarCollapsed === b.commandBarCollapsed
  );
}
