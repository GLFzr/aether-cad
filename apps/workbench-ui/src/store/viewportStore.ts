/**
 * AETHER-CAD · Viewport store (WP-G3)
 * ============================================================================
 * The *presentation* state of the 3D viewport, kept separate from `cadStore`
 * (D-049): camera chrome, display style, section, tool, HUD stats and warnings.
 *
 * Ownership rules
 *  - `cadStore` owns the mesh, selection and kernel warnings. This store only
 *    **mirrors** what the viewport chrome needs (`selectedFaceIds` counts,
 *    `section.value` initialised from `sectionCutZ`); it never mutates cadStore.
 *  - High-frequency data (hover, frame stats) is written at a **sampled** rate
 *    from `Viewport3D` (never inside the rAF loop), so React re-renders stay
 *    bounded.
 * ============================================================================
 */

import { create } from "zustand";
import type { CameraSnapshot } from "../features/viewport/engine/CameraController";
import {
  DEFAULT_SECTION,
  DISPLAY_STYLES,
  type DisplayStyle,
  type SectionAxis,
  type SectionState,
  type SelectionFilter,
  type StandardView,
  type ViewLabel,
  type ViewportMeasurement,
  type ViewportProjection,
  type ViewportSelectionStats,
  type ViewportStats,
  type ViewportTool,
} from "../features/viewport/types";

/** Exhaustive viewport UI state. */
export interface ViewportState {
  /* ── display ─────────────────────────────────────────────────────────── */
  displayStyle: DisplayStyle;
  projection: ViewportProjection;
  viewLabel: ViewLabel;
  showViewCube: boolean;
  showGrid: boolean;

  /* ── interaction ─────────────────────────────────────────────────────── */
  tool: ViewportTool;
  selectionFilter: SelectionFilter;
  section: SectionState;
  hoveredFace: number | null;
  hoveredEdge: number | null;
  selectedFaceIds: number[];
  selectedEdgeIds: number[];
  selectionStats: ViewportSelectionStats;

  /* ── health / stats ──────────────────────────────────────────────────── */
  stats: ViewportStats;
  meshWarnings: string[];
  webglAvailable: boolean;
  cameraSnapshot: CameraSnapshot | null;
  measurements: ViewportMeasurement[];

  /* ── actions ─────────────────────────────────────────────────────────── */
  setDisplayStyle: (style: DisplayStyle) => void;
  cycleDisplayStyle: () => DisplayStyle;
  setProjection: (projection: ViewportProjection) => void;
  toggleProjection: () => ViewportProjection;
  setViewLabel: (label: ViewLabel) => void;
  setShowViewCube: (visible: boolean) => void;
  toggleViewCube: () => boolean;
  setShowGrid: (visible: boolean) => void;
  toggleGrid: () => boolean;
  setTool: (tool: ViewportTool) => void;
  setSelectionFilter: (filter: SelectionFilter) => void;
  setSection: (patch: Partial<SectionState>) => void;
  toggleSection: () => boolean;
  flipSection: () => boolean;
  cycleSectionAxis: () => SectionAxis;
  setHoveredFace: (faceId: number | null) => void;
  setHoveredEdge: (edgeId: number | null) => void;
  setSelectedFaceIds: (faceIds: readonly number[]) => void;
  setSelectedEdgeIds: (edgeIds: readonly number[]) => void;
  setSelectionStats: (stats: ViewportSelectionStats) => void;
  setStats: (stats: Partial<ViewportStats>) => void;
  setMeshWarnings: (warnings: readonly string[]) => void;
  addMeshWarning: (warning: string) => void;
  setWebglAvailable: (available: boolean) => void;
  setCameraSnapshot: (snapshot: CameraSnapshot | null) => void;
  addMeasurement: (measurement: ViewportMeasurement) => void;
  setMeasurements: (measurements: readonly ViewportMeasurement[]) => void;
  clearMeasurements: () => void;
  reset: () => void;
}

/** Default HUD state (also the test baseline). */
export const DEFAULT_VIEWPORT_STATE = {
  displayStyle: "shaded" as DisplayStyle,
  projection: "perspective" as ViewportProjection,
  viewLabel: "iso" as ViewLabel,
  showViewCube: true,
  showGrid: true,
  tool: "select" as ViewportTool,
  selectionFilter: "all" as SelectionFilter,
  section: DEFAULT_SECTION,
  hoveredFace: null as number | null,
  hoveredEdge: null as number | null,
  selectedFaceIds: [] as number[],
  selectedEdgeIds: [] as number[],
  selectionStats: { faces: 0, edges: 0 } as ViewportSelectionStats,
  stats: { triangles: 0, frameMs: 0, calls: 0, frames: 0, rendered: false } as ViewportStats,
  meshWarnings: [] as string[],
  webglAvailable: true,
  cameraSnapshot: null as CameraSnapshot | null,
  measurements: [] as ViewportMeasurement[],
};

const SECTION_AXIS_ORDER: readonly SectionAxis[] = ["z", "x", "y"] as const;

/** Latest measurement list length cap (annotations are session-local). */
const MAX_MEASUREMENTS = 50;

/** Next display style in `W` cycle order. */
export function nextDisplayStyle(style: DisplayStyle): DisplayStyle {
  const index = DISPLAY_STYLES.indexOf(style);
  return DISPLAY_STYLES[(index + 1) % DISPLAY_STYLES.length];
}

/** Next section axis in `section.axis.next` order. */
export function nextSectionAxisOrder(axis: SectionAxis): SectionAxis {
  const index = SECTION_AXIS_ORDER.indexOf(axis);
  return SECTION_AXIS_ORDER[(index + 1) % SECTION_AXIS_ORDER.length];
}

function equalStringArrays(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((value, index) => value === b[index]);
}

/** Zustand store for viewport chrome. */
export const useViewportStore = create<ViewportState>((set, get) => ({
  ...DEFAULT_VIEWPORT_STATE,

  setDisplayStyle: (style) => {
    if (get().displayStyle === style) return;
    set({ displayStyle: style });
  },
  cycleDisplayStyle: () => {
    const next = nextDisplayStyle(get().displayStyle);
    set({ displayStyle: next });
    return next;
  },
  setProjection: (projection) => {
    if (get().projection === projection) return;
    set({ projection });
  },
  toggleProjection: () => {
    const next: ViewportProjection =
      get().projection === "perspective" ? "orthographic" : "perspective";
    set({ projection: next });
    return next;
  },
  setViewLabel: (label) => {
    if (get().viewLabel === label) return;
    set({ viewLabel: label });
  },
  setShowViewCube: (visible) => set({ showViewCube: visible }),
  toggleViewCube: () => {
    const next = !get().showViewCube;
    set({ showViewCube: next });
    return next;
  },
  setShowGrid: (visible) => set({ showGrid: visible }),
  toggleGrid: () => {
    const next = !get().showGrid;
    set({ showGrid: next });
    return next;
  },
  setTool: (tool) => {
    if (get().tool === tool) return;
    set({ tool });
  },
  setSelectionFilter: (filter) => {
    if (get().selectionFilter === filter) return;
    set({ selectionFilter: filter });
  },
  setSection: (patch) => {
    const current = get().section;
    const next: SectionState = {
      enabled: patch.enabled ?? current.enabled,
      axis: patch.axis ?? current.axis,
      value: Number.isFinite(patch.value) ? (patch.value as number) : current.value,
      flipped: patch.flipped ?? current.flipped,
    };
    if (
      current.enabled === next.enabled &&
      current.axis === next.axis &&
      current.flipped === next.flipped &&
      Math.abs(current.value - next.value) < 1e-9
    ) {
      return;
    }
    set({ section: next });
  },
  toggleSection: () => {
    const enabled = !get().section.enabled;
    set({ section: { ...get().section, enabled } });
    return enabled;
  },
  flipSection: () => {
    const flipped = !get().section.flipped;
    set({ section: { ...get().section, flipped } });
    return flipped;
  },
  cycleSectionAxis: () => {
    const axis = nextSectionAxisOrder(get().section.axis);
    set({ section: { ...get().section, axis } });
    return axis;
  },
  setHoveredFace: (faceId) => {
    if (get().hoveredFace === faceId) return;
    set({ hoveredFace: faceId });
  },
  setHoveredEdge: (edgeId) => {
    if (get().hoveredEdge === edgeId) return;
    set({ hoveredEdge: edgeId });
  },
  setSelectedFaceIds: (faceIds) => {
    const current = get().selectedFaceIds;
    if (current.length === faceIds.length && current.every((id, index) => id === faceIds[index])) {
      return;
    }
    const next = [...faceIds];
    set({
      selectedFaceIds: next,
      selectionStats: { faces: next.length, edges: get().selectedEdgeIds.length },
    });
  },
  setSelectedEdgeIds: (edgeIds) => {
    const current = get().selectedEdgeIds;
    if (current.length === edgeIds.length && current.every((id, index) => id === edgeIds[index])) {
      return;
    }
    const next = [...edgeIds];
    set({
      selectedEdgeIds: next,
      selectionStats: { faces: get().selectedFaceIds.length, edges: next.length },
    });
  },
  setSelectionStats: (stats) => {
    const current = get().selectionStats;
    if (current.faces === stats.faces && current.edges === stats.edges) return;
    set({ selectionStats: stats });
  },
  setStats: (stats) => {
    const current = get().stats;
    const next: ViewportStats = { ...current, ...stats };
    if (
      current.triangles === next.triangles &&
      Math.abs(current.frameMs - next.frameMs) < 0.01 &&
      current.calls === next.calls &&
      current.frames === next.frames &&
      current.rendered === next.rendered
    ) {
      return;
    }
    set({ stats: next });
  },
  setMeshWarnings: (warnings) => {
    if (equalStringArrays(get().meshWarnings, warnings)) return;
    set({ meshWarnings: [...warnings] });
  },
  addMeshWarning: (warning) => {
    if (warning.length === 0) return;
    if (get().meshWarnings.includes(warning)) return;
    set({ meshWarnings: [...get().meshWarnings, warning] });
  },
  setWebglAvailable: (available) => {
    if (get().webglAvailable === available) return;
    set({ webglAvailable: available });
  },
  setCameraSnapshot: (snapshot) => set({ cameraSnapshot: snapshot }),
  addMeasurement: (measurement) => {
    const next = [...get().measurements, measurement].slice(-MAX_MEASUREMENTS);
    set({ measurements: next });
  },
  setMeasurements: (measurements) => {
    set({ measurements: measurements.slice(-MAX_MEASUREMENTS) });
  },
  clearMeasurements: () => {
    if (get().measurements.length === 0) return;
    set({ measurements: [] });
  },
  reset: () => set({ ...DEFAULT_VIEWPORT_STATE }),
}));

/** Test helper: restore the default state without recreating the store. */
export function resetViewportStore(): void {
  useViewportStore.getState().reset();
}

/** Standard view labels (re-export for HUD without importing types twice). */
export type { StandardView };
