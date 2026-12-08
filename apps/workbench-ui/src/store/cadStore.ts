import { create } from "zustand";
import {
  BackendError,
  createBackendClient,
  type DecodedMeshPacket,
  type ManufacturingExportKind,
} from "../api/backendClient";
import { normalizeAetherError } from "../api/errors";
import { BACKEND_URL, IS_MOCK_MODE } from "../config/runtime";
import { clamp } from "../lib/format";
import { rewriteParamInSource } from "../lib/params";
import type {
  ConstructiveStepSnapshot,
  SpatialAnchorContract,
  UiParameterContract,
} from "../types/contracts";

export type { ManufacturingExportKind };

export type BackendStatus = "mock" | "offline" | "syncing" | "live" | "error";

/** Patch accepted by `updateFeature`; the step index is managed by the store. */
export type FeaturePatch = Partial<Omit<ConstructiveStepSnapshot, "step_index">>;

/**
 * The offline mock provider is a *separate module* (`providers/aerospaceValveMockProvider.ts`)
 * so production builds can strip it entirely (see `vite.config.ts`). It is only
 * loaded through the dynamic `import()` below, and only when `VITE_USE_MOCK=1`,
 * which is a build-time constant.
 *
 * `typeof import(...)` is a type-only construct: it creates no runtime import
 * edge, so referencing the provider types here does not bundle the module.
 */
type MockProviderModule = typeof import("../providers/aerospaceValveMockProvider");

/**
 * Resolved mock provider module.
 *
 * It is cached because two call sites need it synchronously after boot: the
 * local parameter/source rebuilds and the mock exporters. `ensureMockDataLoaded()`
 * (called from the app bootstrap) is what populates it.
 */
let mockProviderModule: MockProviderModule | null = null;

/**
 * Install the mock provider module. This is the seam `ensureMockDataLoaded()`
 * uses after its dynamic import; it also lets the test fixtures supply the real
 * provider synchronously without weakening the production gate.
 */
export function setMockProviderModule(provider: MockProviderModule | null): void {
  mockProviderModule = provider;
}

/** Current provider module (null until `ensureMockDataLoaded` has run). */
export function getMockProviderModule(): MockProviderModule | null {
  return mockProviderModule;
}

/**
 * Load the offline mock provider on demand.
 *
 * Returns `null` when this build has no mock provider (production), which is the
 * normal case: `VITE_USE_MOCK` is inlined at build time so a production bundle
 * never even reaches the dynamic import.
 */
async function loadMockProviderModule(): Promise<MockProviderModule | null> {
  if (mockProviderModule) return mockProviderModule;
  if (import.meta.env.VITE_USE_MOCK !== "1") return null;
  mockProviderModule = await import("../providers/aerospaceValveMockProvider");
  return mockProviderModule;
}

interface InitialSlice {
  sourceCode: string;
  parameters: UiParameterContract[];
  steps: ConstructiveStepSnapshot[];
  activeStepIndex: number;
  mockMode: boolean;
  backendStatus: BackendStatus;
  mockDataReady: boolean;
}

function createInitialSlice(): InitialSlice {
  // The offline scenario is loaded *asynchronously* (dynamic import), so the
  // store always starts empty and `ensureMockDataLoaded()` fills it in.
  return {
    sourceCode: "",
    parameters: [],
    steps: [],
    activeStepIndex: 0,
    mockMode: IS_MOCK_MODE,
    backendStatus: IS_MOCK_MODE ? "mock" : "offline",
    mockDataReady: !IS_MOCK_MODE,
  };
}

function describeError(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Merge anchor lists by `anchor_id`, the identity shared with the kernel.
 *
 * Incoming entries replace same-id entries in place and new ids append, so a
 * repeated GET refresh is idempotent and never duplicates an anchor.
 */
function mergeSpatialAnchors(
  current: SpatialAnchorContract[],
  incoming: SpatialAnchorContract[]
): SpatialAnchorContract[] {
  const merged = [...current];
  for (const anchor of incoming) {
    const index = merged.findIndex((candidate) => candidate.anchor_id === anchor.anchor_id);
    if (index >= 0) {
      merged[index] = anchor;
    } else {
      merged.push(anchor);
    }
  }
  return merged;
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
  /** Last spatial-anchor sync failure (POST/GET/DELETE); null means the list is in sync. */
  anchorsSyncError: string | null;
  /** True while an anchor request is in flight. */
  anchorsSyncing: boolean;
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
  /**
   * False while the offline mock scenario is still being imported. Always true
   * outside mock mode (there is nothing to load).
   */
  mockDataReady: boolean;

  /**
   * Import + install the offline mock scenario. Called from the app bootstrap
   * when `mockMode` is on; a no-op once loaded or outside mock mode.
   */
  ensureMockDataLoaded: () => Promise<void>;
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
  /**
   * Register a viewport anchor. In live mode the anchor is POSTed to
   * `/api/anchors` and only the server-confirmed contract is stored (no optimistic
   * lie); failures are surfaced through `anchorsSyncError`. Mock mode stays local
   * and never touches the network.
   */
  addSpatialAnchor: (anchor: SpatialAnchorContract) => Promise<void>;
  /** GET `/api/anchors` and merge by `anchor_id` (idempotent refresh). No-op in mock mode. */
  refreshSpatialAnchors: () => Promise<void>;
  /** DELETE `/api/anchors/:id`; the local entry is removed only after the kernel confirms. */
  removeSpatialAnchor: (anchorId: string) => Promise<void>;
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
  anchorsSyncError: null,
  anchorsSyncing: false,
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
  mockDataReady: initial.mockDataReady,

  ensureMockDataLoaded: async () => {
    const state = get();
    if (!state.mockMode || state.mockDataReady) return;
    try {
      const provider = await loadMockProviderModule();
      if (!provider) {
        throw new Error(
          "This build has no offline mock provider. Rebuild with VITE_USE_MOCK=1 or connect the live kernel."
        );
      }
      const data = provider.createMockWorkbenchData();
      set({
        sourceCode: data.sourceCode,
        parameters: data.parameters,
        steps: data.steps,
        activeStepIndex: Math.max(0, data.steps.length - 1),
        mockDataReady: true,
        backendStatus: "mock",
        geometryRevision: get().geometryRevision + 1,
        lastError: null,
        activeDecodedMesh: null,
        activeDecodedMeshStepIndex: null,
      });
    } catch (error) {
      set({ mockDataReady: false, backendStatus: "error", lastError: describeError(error) });
    }
  },

  setSourceCode: (code) => {
    const state = get();
    if (state.mockMode) {
      const provider = getMockProviderModule();
      if (!provider) {
        set({ sourceCode: code, pendingBackendSync: false });
        return;
      }
      const parameters = provider.parseMockParams(code);
      const steps = provider.buildMockSnapshots(parameters);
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
      const provider = getMockProviderModule();
      if (!provider) return;
      const parameters = provider.parseMockParams(sourceCode);
      const steps = provider.buildMockSnapshots(parameters);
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
      const provider = getMockProviderModule();
      if (!provider) return;
      const parameters = provider.parseMockParams(source);
      const steps = provider.buildMockSnapshots(parameters);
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
      const normalized = normalizeAetherError(error);
      /**
       * A kernel that answered with a request-level refusal (HTTP 4xx / JSON-RPC
       * tool error / explicit "unsupported") is ALIVE: the model failed to
       * evaluate, the connection did not fail. Reporting that as `backendStatus:
       * "error"` made the app bar and status bar claim "连接失败" after every
       * bad model edit (W9 / A3-D2, 2026-12-09) — a lie that also disabled the
       * honest retry affordances. Only transport/timeout/5xx failures mean the
       * backend is unreachable.
       */
      const kernelAnswered =
        normalized.kind === "jsonrpc" ||
        normalized.kind === "refused" ||
        normalized.kind === "degraded" ||
        (normalized.kind === "http" && normalized.status !== null && normalized.status < 500);
      set({
        backendStatus: kernelAnswered ? "live" : "error",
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
  addSpatialAnchor: async (anchor) => {
    const state = get();
    if (state.mockMode) {
      // Offline mode: the fabricated scenario owns the state, so the local list is
      // authoritative and no network is touched.
      set({
        spatialAnchors: mergeSpatialAnchors(state.spatialAnchors, [anchor]),
        anchorsSyncError: null,
      });
      return;
    }
    set({ anchorsSyncing: true, anchorsSyncError: null });
    try {
      // Store only what the kernel confirmed: a rejected POST must not leave a
      // phantom anchor (or a "saved" claim) in the local list.
      const stored = await createBackendClient(state.backendUrl).createSpatialAnchor(anchor);
      set((current) => ({
        spatialAnchors: mergeSpatialAnchors(current.spatialAnchors, [stored]),
        anchorsSyncing: false,
        anchorsSyncError: null,
      }));
    } catch (error) {
      set({ anchorsSyncing: false, anchorsSyncError: describeError(error) });
    }
  },

  refreshSpatialAnchors: async () => {
    const state = get();
    // No kernel to ask in mock mode; the deterministic mock geometry is the source of truth.
    if (state.mockMode) return;
    set({ anchorsSyncing: true, anchorsSyncError: null });
    try {
      const response = await createBackendClient(state.backendUrl).fetchSpatialAnchors();
      set((current) => ({
        spatialAnchors: mergeSpatialAnchors(current.spatialAnchors, response.anchors),
        anchorsSyncing: false,
        anchorsSyncError: null,
      }));
    } catch (error) {
      // Keep whatever is already known; only the error is new. The list is not
      // silently cleared and the failure is not swallowed.
      set({ anchorsSyncing: false, anchorsSyncError: describeError(error) });
    }
  },

  removeSpatialAnchor: async (anchorId) => {
    const state = get();
    if (state.mockMode) {
      set((current) => ({
        spatialAnchors: current.spatialAnchors.filter((anchor) => anchor.anchor_id !== anchorId),
        anchorsSyncError: null,
      }));
      return;
    }
    set({ anchorsSyncing: true, anchorsSyncError: null });
    try {
      await createBackendClient(state.backendUrl).deleteSpatialAnchor(anchorId);
      set((current) => ({
        spatialAnchors: current.spatialAnchors.filter((anchor) => anchor.anchor_id !== anchorId),
        anchorsSyncing: false,
        anchorsSyncError: null,
      }));
    } catch (error) {
      set({ anchorsSyncing: false, anchorsSyncError: describeError(error) });
    }
  },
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
    const provider = getMockProviderModule();
    const active = state.steps[state.activeStepIndex];
    set({
      vlmReportMessage: provider
        ? provider.createMockVlmReport(active)
        : "The offline mock provider is unavailable in this build; no inspection was produced.",
    });
  },

  clearLastError: () => set({ lastError: null }),

  exportManufacturingFileAsync: async (kind) => {
    const state = get();
    if (state.mockMode) {
      set({ lastError: null });
      const provider = await loadMockProviderModule();
      if (!provider) {
        throw new BackendError(
          "This build has no offline mock provider. Rebuild with VITE_USE_MOCK=1 or connect the live kernel to export."
        );
      }
      return provider.createMockExport(kind, state.parameters);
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
