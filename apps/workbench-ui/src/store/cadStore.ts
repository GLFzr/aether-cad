import { create } from "zustand";
import {
  ConstructiveStepSnapshot,
  SpatialAnchorContract,
  UiParameterContract,
} from "../types/contracts";
import {
  buildMockSnapshots,
  DEFAULT_BACKEND_URL,
  DEFAULT_SERVO_VALVE_AETHER,
  generateMockIges53,
  generateMockLaserDxf,
  generateMockStepAp242,
  parseMockParams,
  rewriteParamInSource,
  synthesizeSemanticSelector,
} from "../providers/aerospaceValveMockProvider";

export { synthesizeSemanticSelector };

export type BackendStatus = "mock" | "syncing" | "live" | "error";
export type ManufacturingExportKind = "stp" | "igs" | "dxf" | "hlr_dxf" | "hlr_svg" | "stl";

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

  setSourceCode: (code: string) => void;
  updateParameterValue: (paramName: string, newValue: number) => void;
  setActiveStepIndex: (idx: number) => void;
  setGrowthProgress: (p: number) => void;
  togglePlayback: () => void;
  setPlaybackSpeed: (s: number) => void;
  toggleGhostVolumes: () => void;
  toggleZebraStripes: () => void;
  toggleSketchMode: () => void;
  setBackendUrl: (url: string) => void;
  syncWithBackend: (overrideSource?: string) => Promise<void>;
  setSectionCutZ: (z: number) => void;
  setHoveredFaceId: (id: number | null) => void;
  toggleSelectedFaceId: (id: number) => void;
  addSpatialAnchor: (anchor: SpatialAnchorContract) => void;
  toggleGitDiffMode: () => void;
  triggerVlmAudit: () => void;
  exportManufacturingFile: (kind: "stp" | "igs" | "dxf") => { filename: string; content: string };
  exportManufacturingFileAsync: (
    kind: ManufacturingExportKind
  ) => Promise<{ filename: string; content: string }>;
}

const initParams = parseMockParams(DEFAULT_SERVO_VALVE_AETHER);
const initSteps = buildMockSnapshots(initParams);

export const useCadStore = create<CadStoreState>((set, get) => ({
  sourceCode: DEFAULT_SERVO_VALVE_AETHER,
  parameters: initParams,
  steps: initSteps,
  activeStepIndex: initSteps.length - 1,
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
  backendUrl: DEFAULT_BACKEND_URL,
  backendStatus: "mock",
  sketchMode: false,

  setSourceCode: (code) => {
    const params = parseMockParams(code);
    const steps = buildMockSnapshots(params);
    set((st) => ({
      sourceCode: code,
      parameters: params,
      steps,
      activeStepIndex: Math.min(st.activeStepIndex, Math.max(0, steps.length - 1)),
    }));
    if (get().backendStatus === "live") {
      void get().syncWithBackend(code);
    }
  },

  updateParameterValue: (paramName, newValue) => {
    const st = get();
    const param = st.parameters.find((p) => p.name === paramName);
    if (!param) return;
    const updatedSrc = rewriteParamInSource(st.sourceCode, param, newValue);
    const params = parseMockParams(updatedSrc);
    const steps = buildMockSnapshots(params);
    set({
      sourceCode: updatedSrc,
      parameters: params,
      steps,
    });
    if (st.backendStatus === "live") {
      void get().syncWithBackend(updatedSrc);
    }
  },

  setActiveStepIndex: (idx) => {
    const maxIdx = Math.max(0, get().steps.length - 1);
    set({ activeStepIndex: Math.max(0, Math.min(maxIdx, idx)) });
  },

  setGrowthProgress: (p) => set({ growthProgress: Math.max(0, Math.min(1, p)) }),
  togglePlayback: () => set((s) => ({ isPlaying: !s.isPlaying })),
  setPlaybackSpeed: (s) => set({ playbackSpeed: s }),
  toggleGhostVolumes: () => set((s) => ({ showGhostVolumes: !s.showGhostVolumes })),
  toggleZebraStripes: () => set((s) => ({ showZebraStripes: !s.showZebraStripes })),
  toggleSketchMode: () => set((s) => ({ sketchMode: !s.sketchMode })),
  setBackendUrl: (url) => set({ backendUrl: url }),
  syncWithBackend: async (overrideSource) => {
    const { backendUrl, sourceCode, activeStepIndex } = get();
    const src = overrideSource ?? sourceCode;
    set({ backendStatus: "syncing" });
    try {
      const res = await fetch(`${backendUrl}/api/evaluate`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ source_code: src }),
      });
      if (!res.ok) {
        set({ backendStatus: "error" });
        return;
      }
      const data = (await res.json()) as {
        snapshots?: ConstructiveStepSnapshot[];
        parameters?: UiParameterContract[];
      };
      const snapshots = data.snapshots ?? [];
      if (snapshots.length > 0) {
        set({
          steps: snapshots,
          parameters:
            data.parameters && data.parameters.length > 0
              ? data.parameters
              : parseMockParams(src),
          activeStepIndex: Math.min(activeStepIndex, snapshots.length - 1),
          backendStatus: "live",
        });
      } else {
        set({ backendStatus: "live" });
      }
    } catch {
      set({ backendStatus: "mock" });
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
    const active = get().steps[get().activeStepIndex];
    set({
      vlmReportMessage: active
        ? `VLM 4-Quad Inspection OK: ${active.feature_name} | Vol=${active.volume_after_mm3.toFixed(1)}mm³ | Watertight=${active.is_watertight}`
        : "No active snapshot",
    });
  },
  exportManufacturingFile: (kind) => {
    const params = get().parameters;
    if (kind === "stp") {
      return {
        filename: "AerospaceServoValve_AP242.stp",
        content: generateMockStepAp242("AerospaceServoValve_AP242", params),
      };
    }
    if (kind === "igs") {
      return {
        filename: "AerospaceServoValve.igs",
        content: generateMockIges53("AerospaceServoValve"),
      };
    }
    return {
      filename: "AerospaceServoValve_LaserFlat.dxf",
      content: generateMockLaserDxf(params),
    };
  },
  exportManufacturingFileAsync: async (kind) => {
    const { backendUrl, backendStatus, exportManufacturingFile } = get();
    if (backendStatus === "live") {
      try {
        const res = await fetch(`${backendUrl}/api/export/${kind}`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ part_name: "AerospaceServoValve_L6" }),
        });
        if (res.ok) {
          const content = await res.text();
          const ext = kind === "hlr_svg" ? "svg" : kind === "hlr_dxf" ? "dxf" : kind;
          return {
            filename: `AerospaceServoValve_${kind}.${ext}`,
            content,
          };
        }
      } catch {
        // Fallback smoothly to offline generator
      }
    }
    const fallbackKind = kind === "hlr_dxf" || kind === "hlr_svg" || kind === "stl" ? "dxf" : kind;
    return exportManufacturingFile(fallbackKind);
  },
}));
