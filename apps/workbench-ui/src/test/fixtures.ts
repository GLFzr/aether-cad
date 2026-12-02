import { DEFAULT_BACKEND_URL } from "../config/runtime";
import { createMockWorkbenchData, useCadStore } from "../store/cadStore";
import type { ConstructiveStepSnapshot } from "../types/contracts";

/**
 * Deterministic store fixtures for tests. The workbench store is a singleton,
 * so every test seeds the full mutable state it depends on.
 */
function resetCommonState(): void {
  useCadStore.setState({
    growthProgress: 1,
    isPlaying: false,
    playbackSpeed: 1,
    showGhostVolumes: true,
    showZebraStripes: false,
    sectionCutZ: 50,
    hoveredFaceId: null,
    selectedFaceIds: [],
    spatialAnchors: [],
    gitDiffMode: false,
    vlmReportMessage: null,
    sketchMode: false,
    geometryRevision: 0,
    pendingBackendSync: false,
    lastError: null,
    activeDecodedMesh: null,
    activeDecodedMeshStepIndex: null,
    meshLoading: false,
    meshLoadError: null,
  });
}

/** Seed the store with the offline mock scenario (mock mode ON). */
export function seedMockWorkbenchStore(): void {
  const data = createMockWorkbenchData();
  resetCommonState();
  useCadStore.setState({
    sourceCode: data.sourceCode,
    parameters: data.parameters,
    steps: data.steps,
    activeStepIndex: Math.max(0, data.steps.length - 1),
    mockMode: true,
    backendStatus: "mock",
    backendUrl: DEFAULT_BACKEND_URL,
  });
}

/**
 * Seed the store as a live (non-mock) workbench. Parameters/source mirror what
 * a successful `/api/evaluate` round-trip would have produced, but no geometry
 * snapshots exist until the (mocked) kernel answers.
 */
export function seedLiveWorkbenchStore(): void {
  const data = createMockWorkbenchData();
  resetCommonState();
  useCadStore.setState({
    sourceCode: data.sourceCode,
    parameters: data.parameters,
    steps: [],
    activeStepIndex: 0,
    mockMode: false,
    backendStatus: "offline",
    backendUrl: DEFAULT_BACKEND_URL,
  });
}

/** A complete snapshot usable with `addFeature` / `updateFeature`. */
export function makeFeatureSnapshot(
  overrides: Partial<ConstructiveStepSnapshot> = {}
): ConstructiveStepSnapshot {
  const base = createMockWorkbenchData().steps[0];
  return {
    ...base,
    feature_name: "user_added_feature",
    op_kind: "Extrude",
    ...overrides,
  };
}
