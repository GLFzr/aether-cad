import { create } from "zustand";
import {
  BackendError,
  createBackendClient,
  type DecodedMeshPacket,
  type ManufacturingExportKind,
} from "../api/backendClient";
import { BACKEND_URL, IS_MOCK_MODE } from "../config/runtime";
import { clamp } from "../lib/format";
import { rewriteParamInSource } from "../lib/params";
import {
  buildMockSnapshots,
  DEFAULT_SERVO_VALVE_AETHER,
  generateMockIges53,
  generateMockLaserDxf,
  generateMockStepAp242,
  parseMockParams,
  synthesizeSemanticSelector,
} from "../providers/aerospaceValveMockProvider";
import type {
  ConstructiveStepSnapshot,
  SpatialAnchorContract,
  UiParameterContract,
} from "../types/contracts";

export { synthesizeSemanticSelector };
export type { ManufacturingExportKind };

export type BackendStatus = "mock" | "offline" | "syncing" | "live" | "error";

/** Patch accepted by `updateFeature`; the step index is managed by the store. */
export type FeaturePatch = Partial<Omit<ConstructiveStepSnapshot, "step_index">>;

export interface MockWorkbenchData {
  sourceCode: string;
  parameters: UiParameterContract[];
  steps: ConstructiveStepSnapshot[];
}

/**
 * Deterministic offline scenario. Everything here is fabricated placeholder
 * geometry from `providers/aerospaceValveMockProvider.ts` and must only be
 * presented to the user while `VITE_USE_MOCK=1` is active (the UI shows a
 * "MOCK DATA" badge in that mode).
 */
export function createMockWorkbenchData(): MockWorkbenchData {
  const parameters = parseMockParams(DEFAULT_SERVO_VALVE_AETHER);
  const steps = buildMockSnapshots(parameters);
  return { sourceCode: DEFAULT_SERVO_VALVE_AETHER, parameters, steps };
}

interface InitialSlice {
  sourceCode: string;
  parameters: UiParameterContract[];
  steps: ConstructiveStepSnapshot[];
  activeStepIndex: number;
  mockMode: boolean;
  backendStatus: BackendStatus;
}

function createInitialSlice(): InitialSlice {
  if (IS_MOCK_MODE) {
    const data = createMockWorkbenchData();
    return {
      sourceCode: data.sourceCode,
      parameters: data.parameters,
      steps: data.steps,
      activeStepIndex: Math.max(0, data.steps.length - 1),
      mockMode: true,
      backendStatus: "mock",
    };
  }
  // Live mode starts empty: geometry only ever comes from the kernel.
  return {
    sourceCode: "",
    parameters: [],
    steps: [],
    activeStepIndex: 0,
    mockMode: false,
    backendStatus: "offline",
  };
}

function describeError(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function createMockExport(
  kind: ManufacturingExportKind,
  parameters: UiParameterContract[]
): { filename: string; content: string } {
  switch (kind) {
    case "stp":
      return {
        filename: "MOCK_AetherServoValve_AP242.stp",
        content: generateMockStepAp242("MOCK_AetherServoValve_AP242", parameters),
      };
    case "igs":
      return {
        filename: "MOCK_AetherServoValve.igs",
        content: generateMockIges53("MOCK_AetherServoValve"),
      };
    case "dxf":
      return {
        filename: "MOCK_AetherServoValve_LaserFlat.dxf",
        content: generateMockLaserDxf(parameters),
      };
    default:
      throw new BackendError(
        `Mock mode does not implement the '${kind}' exporter. Disable VITE_USE_MOCK and run the live kernel (crates/aether-app) to export it.`
      );
  }
}

export interface CadStoreState {
  sourceCode: string;
  parameters: UiParameterContract[];
  steps: ConstructiveStepSnapshot[];
  activeStepIndex: number;
  growthProgress: number;
  isPlaying: boolean;
  playbackSpeed: number;
  showGhostVolumes: boolean;
  showZebraStripes: boolean;
  sectionCutZ: number;
  hoveredFaceId: number | null;
  selectedFaceIds: number[];
  spatialAnchors: SpatialAnchorContract[];
  gitDiffMode: boolean;
  vlmReportMessage: string | null;
  backendUrl: string;
  backendStatus: BackendStatus;
  sketchMode: boolean;
  /** True while fabricated mock geometry is in use (requires VITE_USE_MOCK=1). */
  mockMode: boolean;
  /** Monotonic counter bumped whenever geometry is rebuilt/replaced. */
  geometryRevision: number;
  /** True when local edits are waiting for a backend rebuild confirmation. */
  pendingBackendSync: boolean;
  lastError: string | null;
  /**
   * Zero-copy mesh packet for the step the user is looking at, streamed from
   * `GET /api/snapshot/:i/binary`. `null` means the viewport renders the JSON
   * tessellation embedded in the `/api/evaluate` snapshot instead (the fallback).
   */
  activeDecodedMesh: DecodedMeshPacket | null;
  /** Index the decoded packet belongs to; guards against out-of-order responses. */
  activeDecodedMeshStepIndex: number | null;
  /** True while a binary mesh fetch is in flight. */
  meshLoading: boolean;
  /** Last binary-mesh failure, surfaced so the UI can explain the JSON fallback. */
  meshLoadError: string | null;

  setSourceCode: (code: string) => void;
  updateParameterValue: (paramName: string, newValue: number) => void;
  addFeature: (snapshot: ConstructiveStepSnapshot) => void;
  updateFeature: (stepIndex: number, patch: FeaturePatch) => void;
  removeFeature: (stepIndex: number) => void;
  setActiveStepIndex: (idx: number) => void;
  setGrowthProgress: (p: number) => void;
  togglePlayback: () => void;
  setPlaybackSpeed: (s: number) => void;
  toggleGhostVolumes: () => void;
  toggleZebraStripes: () => void;
  toggleSketchMode: () => void;
  setBackendUrl: (url: string) => void;
  connectBackend: () => Promise<boolean>;
  syncWithBackend: (overrideSource?: string) => Promise<void>;
  /**
   * Fetch + decode `/api/snapshot/:index/binary` into `activeDecodedMesh`.
   * No-op in mock mode (there is no kernel to ask).
   */
  loadBinaryMeshForStep: (index: number) => Promise<void>;
  setSectionCutZ: (z: number) => void;
  setHoveredFaceId: (id: number | null) => void;
  toggleSelectedFaceId: (id: number) => void;
  addSpatialAnchor: (anchor: SpatialAnchorContract) => void;
  toggleGitDiffMode: () => void;
  triggerVlmAudit: () => void;
  clearLastError: () => void;
  exportManufacturingFileAsync: (
    kind: ManufacturingExportKind
  ) => Promise<{ filename: string; content: string }>;
}

const initial = createInitialSlice();

/**
 * Monotonic token for binary-mesh requests. Rapid step switching can leave more
 * than one fetch in flight; only the newest request is allowed to write state.
 */
let meshRequestToken = 0;

export const useCadStore = create<CadStoreState>((set, get) => ({
  sourceCode: initial.sourceCode,
  parameters: initial.parameters,
  steps: initial.steps,
  activeStepIndex: initial.activeStepIndex,
  growthProgress: 1.0,
  isPlaying: false,
  playbackSpeed: 1.0,
  showGhostVolumes: true,
  showZebraStripes: false,
  sectionCutZ: 50.0,
  hoveredFaceId: null,
  selectedFaceIds: [],
  spatialAnchors: [],
  gitDiffMode: false,
  vlmReportMessage: null,
  backendUrl: BACKEND_URL,
  backendStatus: initial.backendStatus,
  sketchMode: false,
  mockMode: initial.mockMode,
  geometryRevision: 0,
  pendingBackendSync: false,
  lastError: null,
  activeDecodedMesh: null,
  activeDecodedMeshStepIndex: null,
  meshLoading: false,
  meshLoadError: null,

  setSourceCode: (code) => {
    const state = get();
    if (state.mockMode) {
      const parameters = parseMockParams(code);
      const steps = buildMockSnapshots(parameters);
      set({
        sourceCode: code,
        parameters,
        steps,
        activeStepIndex: Math.min(state.activeStepIndex, Math.max(0, steps.length - 1)),
        geometryRevision: state.geometryRevision + 1,
        pendingBackendSync: false,
      });
      return;
    }
    set({ sourceCode: code, pendingBackendSync: true });
    if (state.backendStatus === "live") {
      void get().syncWithBackend(code);
    }
  },

  updateParameterValue: (paramName, newValue) => {
    const state = get();
    const parameter = state.parameters.find((p) => p.name === paramName);
    if (!parameter) return;
    const sourceCode = rewriteParamInSource(state.sourceCode, parameter, newValue);
    const clamped = clamp(newValue, parameter.min, parameter.max);

    if (state.mockMode) {
      const parameters = parseMockParams(sourceCode);
      const steps = buildMockSnapshots(parameters);
      set({
        sourceCode,
        parameters,
        steps,
        activeStepIndex: Math.min(state.activeStepIndex, Math.max(0, steps.length - 1)),
        geometryRevision: state.geometryRevision + 1,
        pendingBackendSync: false,
      });
      return;
    }

    set({
      sourceCode,
      parameters: state.parameters.map((p) =>
        p.name === paramName ? { ...p, value: clamped } : p
      ),
      pendingBackendSync: true,
    });
    void get().syncWithBackend(sourceCode);
  },

  addFeature: (snapshot) => {
    const state = get();
    const stepIndex = state.steps.length;
    const nextStep: ConstructiveStepSnapshot = { ...snapshot, step_index: stepIndex };
    set({
      steps: [...state.steps, nextStep],
      activeStepIndex: stepIndex,
      geometryRevision: state.geometryRevision + 1,
      // The locally edited timeline no longer matches any decoded binary packet.
      activeDecodedMesh: null,
      activeDecodedMeshStepIndex: null,
    });
  },

  updateFeature: (stepIndex, patch) => {
    const state = get();
    if (!state.steps.some((step) => step.step_index === stepIndex)) return;
    set({
      steps: state.steps.map((step) =>
        step.step_index === stepIndex ? { ...step, ...patch, step_index: step.step_index } : step
      ),
      geometryRevision: state.geometryRevision + 1,
      activeDecodedMesh: null,
      activeDecodedMeshStepIndex: null,
    });
  },

  removeFeature: (stepIndex) => {
    const state = get();
    const remaining = state.steps
      .filter((step) => step.step_index !== stepIndex)
      .map((step, index) => ({ ...step, step_index: index }));
    set({
      steps: remaining,
      activeStepIndex: Math.min(state.activeStepIndex, Math.max(0, remaining.length - 1)),
      geometryRevision: state.geometryRevision + 1,
      activeDecodedMesh: null,
      activeDecodedMeshStepIndex: null,
    });
  },

  setActiveStepIndex: (idx) => {
    const maxIdx = Math.max(0, get().steps.length - 1);
    set({ activeStepIndex: clamp(Math.trunc(idx), 0, maxIdx) });
  },

  setGrowthProgress: (p) => set({ growthProgress: clamp(p, 0, 1) }),
  togglePlayback: () => set((s) => ({ isPlaying: !s.isPlaying })),
  setPlaybackSpeed: (s) => set({ playbackSpeed: s }),
  toggleGhostVolumes: () => set((s) => ({ showGhostVolumes: !s.showGhostVolumes })),
  toggleZebraStripes: () => set((s) => ({ showZebraStripes: !s.showZebraStripes })),
  toggleSketchMode: () => set((s) => ({ sketchMode: !s.sketchMode })),

  setBackendUrl: (url) => {
    const normalized = url.trim().replace(/\/+$/, "") || BACKEND_URL;
    set({ backendUrl: normalized });
    if (!get().mockMode) {
      set({ backendStatus: "offline", lastError: null });
    }
  },

  connectBackend: async () => {
    const state = get();
    if (state.mockMode) {
      set({ backendStatus: "mock", lastError: null });
      return true;
    }
    set({ backendStatus: "syncing", lastError: null });
    try {
      const health = await createBackendClient(state.backendUrl).health();
      if (health.status !== "ok") {
        throw new BackendError(`Kernel reported status '${health.status}'.`);
      }
      set({ backendStatus: "live" });
      return true;
    } catch (error) {
      set({ backendStatus: "error", lastError: describeError(error) });
      return false;
    }
  },

  syncWithBackend: async (overrideSource) => {
    const state = get();
    const source = overrideSource ?? state.sourceCode;

    if (state.mockMode) {
      // Offline mode: rebuild the deterministic placeholder geometry locally.
      const parameters = parseMockParams(source);
      const steps = buildMockSnapshots(parameters);
      set({
        parameters,
        steps,
        activeStepIndex: Math.min(state.activeStepIndex, Math.max(0, steps.length - 1)),
        backendStatus: "mock",
        geometryRevision: state.geometryRevision + 1,
        pendingBackendSync: false,
        lastError: null,
      });
      return;
    }

    if (source.trim().length === 0) {
      // Nothing to evaluate yet; just probe the kernel.
      await get().connectBackend();
      return;
    }

    set({ backendStatus: "syncing", pendingBackendSync: true });
    try {
      const result = await createBackendClient(state.backendUrl).evaluate(source);
      // Any binary packet loaded for the previous timeline is now stale.
      meshRequestToken += 1;
      set((current) => ({
        steps: result.snapshots,
        parameters: result.parameters,
        activeStepIndex: Math.min(
          current.activeStepIndex,
          Math.max(0, result.snapshots.length - 1)
        ),
        backendStatus: "live",
        pendingBackendSync: false,
        geometryRevision: current.geometryRevision + 1,
        lastError: null,
        activeDecodedMesh: null,
        activeDecodedMeshStepIndex: null,
        meshLoading: false,
        meshLoadError: null,
      }));
    } catch (error) {
      set({
        backendStatus: "error",
        pendingBackendSync: false,
        lastError: describeError(error),
      });
    }
  },

  loadBinaryMeshForStep: async (index) => {
    const state = get();
    // No kernel to ask in mock mode: the deterministic mock geometry is the source of truth.
    if (state.mockMode) return;
    if (!Number.isInteger(index) || index < 0) {
      set({
        activeDecodedMesh: null,
        activeDecodedMeshStepIndex: null,
        meshLoading: false,
        meshLoadError: `Snapshot index must be a non-negative integer, got ${index}.`,
      });
      return;
    }

    meshRequestToken += 1;
    const token = meshRequestToken;
    set({ meshLoading: true, meshLoadError: null });
    try {
      const mesh = await createBackendClient(state.backendUrl).fetchSnapshotMesh(index);
      if (get().mockMode || token !== meshRequestToken) return; // superseded by a newer step
      set({
        activeDecodedMesh: mesh,
        activeDecodedMeshStepIndex: index,
        meshLoading: false,
        meshLoadError: null,
      });
    } catch (error) {
      if (token !== meshRequestToken) return;
      // Keep the JSON tessellation path alive: the viewport falls back to it.
      set({
        activeDecodedMesh: null,
        activeDecodedMeshStepIndex: null,
        meshLoading: false,
        meshLoadError: describeError(error),
      });
    }
  },

  setSectionCutZ: (z) => set({ sectionCutZ: z }),
  setHoveredFaceId: (id) => set({ hoveredFaceId: id }),
  toggleSelectedFaceId: (id) =>
    set((s) => ({
      selectedFaceIds: s.selectedFaceIds.includes(id)
        ? s.selectedFaceIds.filter((x) => x !== id)
        : [...s.selectedFaceIds, id],
    })),
  addSpatialAnchor: (anchor) =>
    set((s) => ({ spatialAnchors: [...s.spatialAnchors, anchor] })),
  toggleGitDiffMode: () => set((s) => ({ gitDiffMode: !s.gitDiffMode })),

  triggerVlmAudit: () => {
    const state = get();
    if (!state.mockMode) {
      set({
        vlmReportMessage:
          "VLM audit is not exposed by the live kernel (no /api/vlm endpoint). No inspection was produced.",
      });
      return;
    }
    const active = state.steps[state.activeStepIndex];
    set({
      vlmReportMessage: active
        ? `[MOCK] VLM 4-Quad Inspection: ${active.feature_name} | Vol=${active.volume_after_mm3.toFixed(1)}mm³ | Watertight=${active.is_watertight}`
        : "No active snapshot",
    });
  },

  clearLastError: () => set({ lastError: null }),

  exportManufacturingFileAsync: async (kind) => {
    const state = get();
    if (state.mockMode) {
      set({ lastError: null });
      return createMockExport(kind, state.parameters);
    }
    try {
      const exported = await createBackendClient(state.backendUrl).exportManufacturing(
        kind,
        "AetherPart"
      );
      set({ lastError: null });
      return { filename: exported.filename, content: exported.content };
    } catch (error) {
      set({ lastError: describeError(error) });
      throw error;
    }
  },
}));
