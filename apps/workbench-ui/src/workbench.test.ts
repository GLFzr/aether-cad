import React from "react";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  AETHER_MESH_MAGIC,
  BackendError,
  BinaryMeshProtocolError,
  MESH_HEADER_BYTES,
  createBackendClient,
  decodeMeshPacket,
  type FetchLike,
} from "./api/backendClient";
import { AutoParamPanel } from "./components/AutoParamPanel";
import { MockDataBadge } from "./components/MockDataBadge";
import {
  DEFAULT_BACKEND_URL,
  IS_MOCK_MODE,
  isMockModeEnabled,
  resolveBackendUrl,
} from "./config/runtime";
import {
  clamp,
  formatArea,
  formatDimension,
  formatLengthMm,
  formatNumber,
  formatPercent,
  formatTolerance,
  formatVolume,
  formatVolumeDelta,
  fromMillimeters,
  isLengthUnit,
  quantize,
  toMillimeters,
  unitSuffix,
} from "./lib/format";
import { formatParameterLiteral, rewriteParamInSource } from "./lib/params";
import {
  createDisposalRegistry,
  resolveMeshSource,
  scalePositionsForGrowth,
} from "./lib/meshSource";
import {
  DEFAULT_SERVO_VALVE_AETHER,
  parseMockParams,
} from "./providers/aerospaceValveMockProvider";
import * as mockProviderModule from "./providers/aerospaceValveMockProvider";
import { setMockProviderModule, useCadStore } from "./store/cadStore";
import type { SpatialAnchorContract } from "./types/contracts";
import {
  createMockWorkbenchData,
  makeFeatureSnapshot,
  seedLiveWorkbenchStore,
  seedMockWorkbenchStore,
} from "./test/fixtures";

// Captured before any test mutates the singleton store: proves the mock
// provider is only wired in when VITE_USE_MOCK=1 (the test runner leaves it unset).
const INITIAL_MOCK_MODE = useCadStore.getState().mockMode;
const INITIAL_STEP_COUNT = useCadStore.getState().steps.length;
const INITIAL_MOCK_READY = useCadStore.getState().mockDataReady;

// ---------------------------------------------------------------------------
// Fixtures / helpers
// ---------------------------------------------------------------------------

function jsonResponse(payload: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    headers: { get: () => "application/json" },
    json: async () => payload,
    text: async () => JSON.stringify(payload),
    arrayBuffer: async () => new ArrayBuffer(0),
  } as unknown as Response;
}

function textResponse(content: string, contentType = "text/plain"): Response {
  return {
    ok: true,
    status: 200,
    headers: { get: () => contentType },
    text: async () => content,
    json: async () => ({}),
    arrayBuffer: async () => new ArrayBuffer(0),
  } as unknown as Response;
}

function binaryResponse(buffer: ArrayBuffer): Response {
  return {
    ok: true,
    status: 200,
    headers: { get: () => "application/octet-stream" },
    arrayBuffer: async () => buffer,
    text: async () => "",
    json: async () => ({}),
  } as unknown as Response;
}

/**
 * Independent encoder for the 64-byte binary mesh protocol implemented by
 * `crates/aether-app/src/commands.rs::pack_snapshot_to_binary_buffer`.
 */
function buildMeshPacket(options: { ghost?: boolean } = {}): ArrayBuffer {
  const vertexCount = 3;
  const indexCount = 3;
  const triangleCount = 1;
  const edgeFloatCount = 7;
  const ghostVertexCount = options.ghost ? 2 : 0;
  const ghostIndexCount = options.ghost ? 3 : 0;
  const floatCount =
    3 * vertexCount +
    3 * vertexCount +
    vertexCount +
    edgeFloatCount +
    (options.ghost ? 3 * ghostVertexCount + 3 * ghostVertexCount + ghostVertexCount : 0);
  const uintCount = indexCount + triangleCount + (options.ghost ? ghostIndexCount : 0);
  const buffer = new ArrayBuffer(MESH_HEADER_BYTES + 4 * (floatCount + uintCount));
  const view = new DataView(buffer);
  view.setUint32(0, AETHER_MESH_MAGIC, true);
  view.setUint32(4, 1, true);
  view.setUint32(8, 2, true);
  view.setUint32(12, vertexCount, true);
  view.setUint32(16, indexCount, true);
  view.setUint32(20, triangleCount, true);
  view.setUint32(24, edgeFloatCount, true);
  view.setUint32(28, options.ghost ? 1 : 0, true);
  view.setUint32(32, ghostVertexCount, true);
  view.setUint32(36, ghostIndexCount, true);
  view.setFloat64(40, 12345.5, true);
  view.setFloat64(48, -240.25, true);

  let offset = MESH_HEADER_BYTES;
  const writeF32 = (values: number[]) => {
    new Float32Array(buffer, offset, values.length).set(values);
    offset += values.length * 4;
  };
  const writeU32 = (values: number[]) => {
    new Uint32Array(buffer, offset, values.length).set(values);
    offset += values.length * 4;
  };

  writeF32([0, 0, 0, 10, 0, 0, 0, 10, 0]);
  writeF32([0, 0, 1, 0, 0, 1, 0, 0, 1]);
  writeF32([1, 1, 1]);
  writeU32([0, 1, 2]);
  writeU32([42]);
  writeF32([0, 0, 0, 10, 0, 0, 1]);
  if (options.ghost) {
    writeF32([0, 0, 0, 1, 0, 0]);
    writeF32([0, 0, 1, 0, 0, 1]);
    writeF32([1, 1]);
    writeU32([0, 1, 2]);
  }
  return buffer;
}

function flushAsync(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

const SPATIAL_ANCHOR: SpatialAnchorContract = {
  anchor_id: "@SpatialAnchor_01",
  target_feature_name: "main_servo_bore",
  picked_face_ids: [7],
  picked_edge_ids: [],
  brush_stroke_world_pts: [
    [1, 2, 3],
    [4, 5, 6],
  ],
  local_normal: [0, 0, 1],
  inferred_semantic_selector: 'faces(normal ~ +Z && from_feature("main_servo_bore"))',
  user_prompt_note: "test brush stroke",
};

// ---------------------------------------------------------------------------
// Mock-mode gating (VITE_USE_MOCK)
// ---------------------------------------------------------------------------

describe("mock provider gating", () => {
  it("only accepts the explicit VITE_USE_MOCK=1 flag", () => {
    expect(isMockModeEnabled("1")).toBe(true);
    expect(isMockModeEnabled(1)).toBe(true);
    expect(isMockModeEnabled("0")).toBe(false);
    expect(isMockModeEnabled("true")).toBe(false);
    expect(isMockModeEnabled("")).toBe(false);
    expect(isMockModeEnabled(null)).toBe(false);
    expect(isMockModeEnabled(false)).toBe(false);
    // No argument at all reads import.meta.env.VITE_USE_MOCK.
    expect(isMockModeEnabled()).toBe(IS_MOCK_MODE);
  });

  it("resolves the backend URL with the 7878 default and no trailing slash", () => {
    expect(resolveBackendUrl("http://127.0.0.1:9000/")).toBe("http://127.0.0.1:9000");
    expect(resolveBackendUrl(undefined)).toBe(DEFAULT_BACKEND_URL);
    expect(resolveBackendUrl("   ")).toBe(DEFAULT_BACKEND_URL);
    expect(DEFAULT_BACKEND_URL).toBe("http://127.0.0.1:7878");
  });

  it("initializes the store from the mock provider only when the flag is set", () => {
    expect(IS_MOCK_MODE).toBe(import.meta.env.VITE_USE_MOCK === "1");
    expect(INITIAL_MOCK_MODE).toBe(IS_MOCK_MODE);
    // The fabricated offline scenario is imported on demand (so it never lands in
    // a production bundle), which means the store always boots with an empty
    // timeline; live mode has nothing to load, mock mode waits for the import.
    expect(INITIAL_STEP_COUNT).toBe(0);
    expect(INITIAL_MOCK_READY).toBe(!IS_MOCK_MODE);
  });

  it("loads the full mock workbench data on demand", async () => {
    // Simulate a fresh `VITE_USE_MOCK=1` boot: lazy state, provider not imported yet.
    vi.stubEnv("VITE_USE_MOCK", "1");
    setMockProviderModule(null);
    useCadStore.setState({
      sourceCode: "",
      parameters: [],
      steps: [],
      activeStepIndex: 0,
      mockMode: true,
      mockDataReady: false,
      backendStatus: "mock",
    });

    await useCadStore.getState().ensureMockDataLoaded();

    const state = useCadStore.getState();
    expect(state.mockDataReady).toBe(true);
    // Same observable scenario the synchronous `createInitialSlice()` used to
    // produce: four fabricated steps, five parameters, the servo-valve source.
    expect(state.steps).toHaveLength(4);
    expect(state.steps.map((s) => s.feature_name)).toEqual([
      "valve_housing_base",
      "main_servo_bore",
      "bolt_circle_6xM6",
      "top_edge_fillet",
    ]);
    expect(state.parameters).toHaveLength(5);
    expect(state.sourceCode).toContain("body_length");
    expect(state.activeStepIndex).toBe(3);
    expect(state.backendStatus).toBe("mock");
    expect(state.lastError).toBeNull();
  });

  it("is a no-op when the mock scenario is already loaded", async () => {
    seedMockWorkbenchStore();
    const before = useCadStore.getState();
    await useCadStore.getState().ensureMockDataLoaded();
    const after = useCadStore.getState();
    expect(after.steps).toBe(before.steps);
    expect(after.geometryRevision).toBe(before.geometryRevision);
    expect(after.mockDataReady).toBe(true);
  });
});

// ---------------------------------------------------------------------------
// Dimension / unit formatting helpers
// ---------------------------------------------------------------------------

describe("dimension and unit formatting", () => {
  it("maps physical units to display suffixes", () => {
    expect(unitSuffix("Millimeter")).toBe("mm");
    expect(unitSuffix("Centimeter")).toBe("cm");
    expect(unitSuffix("Meter")).toBe("m");
    expect(unitSuffix("Inch")).toBe("in");
    expect(unitSuffix("Degree")).toBe("°");
    expect(unitSuffix("MegaPascal")).toBe("MPa");
    expect(unitSuffix("Dimensionless")).toBe("");
    expect(isLengthUnit("Millimeter")).toBe(true);
    expect(isLengthUnit("Degree")).toBe(false);
  });

  it("converts between millimetres and contract units", () => {
    expect(fromMillimeters(25.4, "Inch")).toBeCloseTo(1, 9);
    expect(fromMillimeters(10, "Centimeter")).toBeCloseTo(1, 9);
    expect(fromMillimeters(1200, "Meter")).toBeCloseTo(1.2, 9);
    expect(fromMillimeters(90, "Degree")).toBe(90);
    expect(toMillimeters(1, "Inch")).toBeCloseTo(25.4, 9);
    expect(toMillimeters(2, "Centimeter")).toBeCloseTo(20, 9);
    expect(toMillimeters(1.2, "Meter")).toBeCloseTo(1200, 9);
  });

  it("formats dimensions with fixed decimals and unit suffixes", () => {
    expect(formatDimension(120, "Millimeter")).toBe("120.00 mm");
    expect(formatDimension(25.4, "Inch")).toBe("1.00 in");
    expect(formatDimension(10, "Centimeter")).toBe("1.00 cm");
    expect(formatDimension(1200, "Meter")).toBe("1.20 m");
    expect(formatDimension(30, "Degree")).toBe("30.00°");
    expect(formatDimension(5, "Dimensionless")).toBe("5.00");
    expect(formatLengthMm(50.04, 1)).toBe("50.0 mm");
  });

  it("formats PMI tolerance pairs", () => {
    expect(formatTolerance(0.021, -0.021)).toBe("±0.021");
    expect(formatTolerance(0.05, -0.01)).toBe("+0.050 / -0.010");
    expect(formatTolerance(0.05, null)).toBe("+0.050 / -0");
    expect(formatTolerance(null, -0.02)).toBe("+0 / -0.020");
    expect(formatTolerance(null, null)).toBe("");
    expect(formatTolerance(undefined, undefined)).toBe("");
  });

  it("formats volumes, deltas, areas and percentages", () => {
    expect(formatVolume(620000)).toBe("620,000 mm³");
    expect(formatVolume(1234.4, 0)).toBe("1,234 mm³");
    expect(formatVolumeDelta(1234)).toBe("+1,234 mm³");
    expect(formatVolumeDelta(-240)).toBe("-240 mm³");
    expect(formatVolumeDelta(0)).toBe("0 mm³");
    expect(formatArea(1234.5, 1)).toBe("1,234.5 mm²");
    expect(formatPercent(0.5)).toBe("50%");
    expect(formatPercent(0.825, 1)).toBe("82.5%");
    expect(formatPercent(Number.NaN)).toBe("—");
    expect(formatNumber(Number.NaN)).toBe("—");
  });

  it("clamps and quantizes values", () => {
    expect(clamp(5, 0, 3)).toBe(3);
    expect(clamp(-5, 0, 3)).toBe(0);
    expect(clamp(2, 0, 3)).toBe(2);
    expect(clamp(Number.NaN, 2, 4)).toBe(2);
    expect(quantize(1.234, 0.5)).toBeCloseTo(1.0, 9);
    expect(quantize(1.3, 0.5)).toBe(1.5);
    expect(quantize(1.234, 0)).toBe(1.234);
    expect(quantize(Number.NaN, 0.5)).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// AetherScript parameter rewriting
// ---------------------------------------------------------------------------

describe("parameter source rewriting", () => {
  it("parses the five servo-valve parameters and their PMI tolerance", () => {
    const params = parseMockParams(DEFAULT_SERVO_VALVE_AETHER);
    expect(params).toHaveLength(5);
    expect(params.map((p) => p.name)).toEqual([
      "body_length",
      "body_width",
      "body_height",
      "bore_diam",
      "edge_fillet",
    ]);
    const bore = params[3];
    expect(bore.tolerance_upper).toBeCloseTo(0.021, 9);
    expect(bore.tolerance_lower).toBeCloseTo(-0.021, 9);
    expect(params[0].min).toBe(60);
    expect(params[0].max).toBe(250);
  });

  it("rewrites a single literal without disturbing the surrounding program", () => {
    const params = parseMockParams(DEFAULT_SERVO_VALVE_AETHER);
    const rewritten = rewriteParamInSource(DEFAULT_SERVO_VALVE_AETHER, params[0], 155);
    expect(rewritten).toContain("155.000mm");
    expect(rewritten).not.toContain("120.000mm");
    expect(rewritten).toContain("// AETHER-CAD Aerospace");
    expect(rewritten).toContain('param body_width = 80.000mm;');
    expect(parseMockParams(rewritten)[0].value).toBe(155);
  });

  it("clamps out-of-range edits to the declared min/max", () => {
    const params = parseMockParams(DEFAULT_SERVO_VALVE_AETHER);
    const tooBig = rewriteParamInSource(DEFAULT_SERVO_VALVE_AETHER, params[0], 999);
    expect(tooBig).toContain("250.000mm");
    const tooSmall = rewriteParamInSource(DEFAULT_SERVO_VALVE_AETHER, params[0], 1);
    expect(tooSmall).toContain("60.000mm");
  });

  it("preserves an asymmetric tolerance suffix and formats literals", () => {
    const params = parseMockParams(DEFAULT_SERVO_VALVE_AETHER);
    const rewritten = rewriteParamInSource(DEFAULT_SERVO_VALVE_AETHER, params[3], 32);
    expect(rewritten).toContain("32.000mm +-0.021mm");
    expect(formatParameterLiteral(12.5, "Millimeter")).toBe("12.500mm");
    expect(formatParameterLiteral(4, "Inch")).toBe("4.000in");
  });

  it("rejects a stale literal span instead of corrupting the source", () => {
    const params = parseMockParams(DEFAULT_SERVO_VALVE_AETHER);
    const stale = {
      ...params[0],
      literal_span: { ...params[0].literal_span, start_byte: 10_000, end_byte: 10_010 },
    };
    expect(() => rewriteParamInSource(DEFAULT_SERVO_VALVE_AETHER, stale, 100)).toThrow(
      /literal span/i
    );
  });
});

// ---------------------------------------------------------------------------
// cadStore state machine
// ---------------------------------------------------------------------------

describe("cadStore state transitions", () => {
  beforeEach(() => {
    seedMockWorkbenchStore();
  });

  it("updates a parameter, rewrites the source and rebuilds geometry", () => {
    const before = useCadStore.getState();
    expect(before.parameters.find((p) => p.name === "body_length")?.value).toBe(120);

    before.updateParameterValue("body_length", 155);
    const after = useCadStore.getState();

    expect(after.parameters.find((p) => p.name === "body_length")?.value).toBe(155);
    expect(after.parameters).toHaveLength(5);
    expect(after.sourceCode).toContain("155.000mm");
    expect(after.steps[0].volume_after_mm3).toBeCloseTo(155 * 80 * 50, 6);
    expect(after.geometryRevision).toBe(before.geometryRevision + 1);
    // Local rebuild completed immediately, so nothing is pending on the kernel.
    expect(after.pendingBackendSync).toBe(false);
  });

  it("adds a constructive feature and selects it", () => {
    const before = useCadStore.getState();
    expect(before.steps).toHaveLength(4);

    before.addFeature(makeFeatureSnapshot({ feature_name: "user_boss", volume_after_mm3: 123456 }));
    const after = useCadStore.getState();

    expect(after.steps).toHaveLength(5);
    expect(after.steps[4].feature_name).toBe("user_boss");
    expect(after.steps[4].step_index).toBe(4);
    expect(after.activeStepIndex).toBe(4);
    expect(after.geometryRevision).toBe(before.geometryRevision + 1);
  });

  it("updates a feature in place and ignores unknown feature indices", () => {
    const store = useCadStore.getState();
    const revisionBefore = store.geometryRevision;

    store.updateFeature(1, { feature_name: "bore_v2", volume_after_mm3: 111111 });
    const updated = useCadStore.getState();
    expect(updated.steps).toHaveLength(4);
    expect(updated.steps[1].feature_name).toBe("bore_v2");
    expect(updated.steps[1].volume_after_mm3).toBe(111111);
    expect(updated.steps[1].step_index).toBe(1);
    expect(updated.geometryRevision).toBe(revisionBefore + 1);

    const revisionAfterUpdate = updated.geometryRevision;
    updated.updateFeature(42, { feature_name: "ghost" });
    expect(useCadStore.getState().geometryRevision).toBe(revisionAfterUpdate);
    expect(useCadStore.getState().steps.map((s) => s.feature_name)).toContain(
      "valve_housing_base"
    );
  });

  it("removes a feature, renumbers the timeline and clamps the active step", () => {
    const store = useCadStore.getState();
    expect(store.activeStepIndex).toBe(3);

    store.removeFeature(1);
    const after = useCadStore.getState();

    expect(after.steps).toHaveLength(3);
    expect(after.steps.map((s) => s.step_index)).toEqual([0, 1, 2]);
    expect(after.steps.map((s) => s.feature_name)).toEqual([
      "valve_housing_base",
      "bolt_circle_6xM6",
      "top_edge_fillet",
    ]);
    expect(after.activeStepIndex).toBe(2);
    expect(after.geometryRevision).toBe(store.geometryRevision + 1);
  });

  it("tracks hover/selection state and spatial anchors", () => {
    const store = useCadStore.getState();

    store.setHoveredFaceId(7);
    expect(useCadStore.getState().hoveredFaceId).toBe(7);

    store.toggleSelectedFaceId(7);
    expect(useCadStore.getState().selectedFaceIds).toEqual([7]);
    store.toggleSelectedFaceId(2);
    expect(useCadStore.getState().selectedFaceIds).toEqual([7, 2]);
    store.toggleSelectedFaceId(7);
    expect(useCadStore.getState().selectedFaceIds).toEqual([2]);

    store.addSpatialAnchor(SPATIAL_ANCHOR);
    expect(useCadStore.getState().spatialAnchors).toHaveLength(1);
    expect(useCadStore.getState().spatialAnchors[0].inferred_semantic_selector).toContain(
      "from_feature"
    );
  });

  it("clamps timeline navigation, growth and section cut values", () => {
    const store = useCadStore.getState();
    store.setActiveStepIndex(999);
    expect(useCadStore.getState().activeStepIndex).toBe(3);
    store.setActiveStepIndex(-2);
    expect(useCadStore.getState().activeStepIndex).toBe(0);

    store.setGrowthProgress(2);
    expect(useCadStore.getState().growthProgress).toBe(1);
    store.setGrowthProgress(-1);
    expect(useCadStore.getState().growthProgress).toBe(0);

    store.setSectionCutZ(33.5);
    expect(useCadStore.getState().sectionCutZ).toBe(33.5);
    store.togglePlayback();
    expect(useCadStore.getState().isPlaying).toBe(true);
    store.setPlaybackSpeed(2);
    expect(useCadStore.getState().playbackSpeed).toBe(2);
  });

  it("rebuilds locally in mock mode without touching the network", async () => {
    const fetchSpy = vi.fn<FetchLike>();
    vi.stubGlobal("fetch", fetchSpy);
    const revisionBefore = useCadStore.getState().geometryRevision;

    await useCadStore.getState().syncWithBackend();

    expect(fetchSpy).not.toHaveBeenCalled();
    const after = useCadStore.getState();
    expect(after.backendStatus).toBe("mock");
    expect(after.steps).toHaveLength(4);
    expect(after.geometryRevision).toBe(revisionBefore + 1);
    expect(after.pendingBackendSync).toBe(false);
  });

  it("labels mock-mode exports as MOCK_ and never calls the kernel", async () => {
    const fetchSpy = vi.fn<FetchLike>();
    vi.stubGlobal("fetch", fetchSpy);

    const stp = await useCadStore.getState().exportManufacturingFileAsync("stp");
    expect(stp.filename.startsWith("MOCK_")).toBe(true);
    expect(stp.content).toContain("AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF");

    const dxf = await useCadStore.getState().exportManufacturingFileAsync("dxf");
    expect(dxf.content).toContain("CUT_OUTER");
    expect(dxf.content).toContain("CUT_INNER");

    expect(fetchSpy).not.toHaveBeenCalled();
    // Mock mode must not pretend to implement exporters it does not have.
    await expect(
      useCadStore.getState().exportManufacturingFileAsync("hlr_svg")
    ).rejects.toThrow(/mock mode does not implement/i);
  });

  it("only claims a VLM audit result in mock mode", () => {
    const store = useCadStore.getState();
    store.triggerVlmAudit();
    const mockMessage = useCadStore.getState().vlmReportMessage ?? "";
    expect(mockMessage).toContain("[MOCK]");
    expect(mockMessage).toContain("top_edge_fillet");

    seedLiveWorkbenchStore();
    useCadStore.getState().triggerVlmAudit();
    const liveMessage = useCadStore.getState().vlmReportMessage ?? "";
    expect(liveMessage).toContain("not exposed");
    expect(liveMessage).not.toContain("OK");
  });
});

// ---------------------------------------------------------------------------
// Live backend integration (mocked fetch — no server required)
// ---------------------------------------------------------------------------

describe("live backend integration", () => {
  beforeEach(() => {
    seedLiveWorkbenchStore();
  });

  it("probes /api/health before evaluating any geometry", async () => {
    const fetchMock = vi.fn<FetchLike>(async () =>
      jsonResponse({ status: "ok", kernel: "AETHER-KERNEL-L6" })
    );
    vi.stubGlobal("fetch", fetchMock);

    const connected = await useCadStore.getState().connectBackend();

    expect(connected).toBe(true);
    expect(useCadStore.getState().backendStatus).toBe("live");
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/health`);
    expect(fetchMock.mock.calls[0][1]).toEqual({ method: "GET" });
  });

  it("reports a failed health probe without fabricating geometry", async () => {
    const fetchMock = vi.fn<FetchLike>(async () => {
      throw new Error("ECONNREFUSED 127.0.0.1:7878");
    });
    vi.stubGlobal("fetch", fetchMock);

    const connected = await useCadStore.getState().connectBackend();
    const state = useCadStore.getState();

    expect(connected).toBe(false);
    expect(state.backendStatus).toBe("error");
    expect(state.lastError).toContain("ECONNREFUSED");
    expect(state.steps).toHaveLength(0);
    expect(state.mockMode).toBe(false);
  });

  it("replaces the timeline with /api/evaluate snapshots", async () => {
    const fixture = createMockWorkbenchData();
    const fetchMock = vi.fn<FetchLike>(async () =>
      jsonResponse({
        snapshots: fixture.steps.slice(0, 2),
        parameters: fixture.parameters,
        evaluation: { ok: true },
      })
    );
    vi.stubGlobal("fetch", fetchMock);

    await useCadStore.getState().syncWithBackend("box(dx = 10mm);");
    const after = useCadStore.getState();

    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/evaluate`);
    expect(fetchMock.mock.calls[0][1]?.method).toBe("POST");
    expect(JSON.parse(String(fetchMock.mock.calls[0][1]?.body))).toEqual({
      source_code: "box(dx = 10mm);",
    });
    expect(after.backendStatus).toBe("live");
    expect(after.steps).toHaveLength(2);
    expect(after.parameters).toHaveLength(5);
    expect(after.activeStepIndex).toBe(0);
    expect(after.pendingBackendSync).toBe(false);
    expect(after.lastError).toBeNull();
    expect(after.geometryRevision).toBe(1);
  });

  it("marks the kernel error and keeps the mock data out when evaluation fails", async () => {
    const fetchMock = vi.fn<FetchLike>(async () => {
      throw new Error("kernel exploded");
    });
    vi.stubGlobal("fetch", fetchMock);

    await useCadStore.getState().syncWithBackend("box(dx = 10mm);");
    const after = useCadStore.getState();

    expect(after.backendStatus).toBe("error");
    expect(after.lastError).toContain("kernel exploded");
    expect(after.steps).toHaveLength(0);
    expect(after.mockMode).toBe(false);
    expect(after.pendingBackendSync).toBe(false);
  });

  it("flags pending backend sync while a parameter edit rebuilds", async () => {
    const fetchMock = vi.fn<FetchLike>(async () =>
      jsonResponse({ snapshots: [], parameters: [] })
    );
    vi.stubGlobal("fetch", fetchMock);
    const revisionBefore = useCadStore.getState().geometryRevision;

    useCadStore.getState().updateParameterValue("body_length", 150);
    const pending = useCadStore.getState();
    expect(pending.pendingBackendSync).toBe(true);
    expect(pending.sourceCode).toContain("150.000mm");
    expect(pending.parameters[0].value).toBe(150);

    await flushAsync();
    const settled = useCadStore.getState();
    expect(settled.pendingBackendSync).toBe(false);
    expect(settled.backendStatus).toBe("live");
    expect(settled.geometryRevision).toBe(revisionBefore + 1);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/evaluate`);
  });

  it("exports manufacturing files through /api/export/:kind", async () => {
    const fetchMock = vi.fn<FetchLike>(async () =>
      textResponse("ISO-10303-21;\nHEADER;", "text/plain")
    );
    vi.stubGlobal("fetch", fetchMock);

    const exported = await useCadStore.getState().exportManufacturingFileAsync("stp");

    expect(exported.filename).toBe("AetherPart_stp.stp");
    expect(exported.content).toContain("ISO-10303-21;");
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/export/stp`);
    expect(JSON.parse(String(fetchMock.mock.calls[0][1]?.body))).toEqual({
      part_name: "AetherPart",
    });
  });

  it("surfaces export failures instead of silently generating mock STEP", async () => {
    const fetchMock = vi.fn<FetchLike>(async () => {
      throw new Error("kernel offline");
    });
    vi.stubGlobal("fetch", fetchMock);

    await expect(
      useCadStore.getState().exportManufacturingFileAsync("stp")
    ).rejects.toBeInstanceOf(BackendError);
    expect(useCadStore.getState().lastError).toContain("kernel offline");
  });
});

// ---------------------------------------------------------------------------
// Spatial-anchor channel (T11.3): viewport producer -> HTTP -> MCP workspace state
// ---------------------------------------------------------------------------

describe("spatial-anchor channel", () => {
  beforeEach(() => {
    seedLiveWorkbenchStore();
  });

  it("POSTs the full anchor contract and stores only the server-confirmed anchor", async () => {
    const stored: SpatialAnchorContract = { ...SPATIAL_ANCHOR, anchor_id: "@SpatialAnchor_02" };
    const fetchMock = vi.fn<FetchLike>(async () =>
      jsonResponse({ anchor: stored, count: 1 }, 201)
    );
    vi.stubGlobal("fetch", fetchMock);

    await useCadStore.getState().addSpatialAnchor(SPATIAL_ANCHOR);

    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/anchors`);
    expect(fetchMock.mock.calls[0][1]?.method).toBe("POST");
    expect(JSON.parse(String(fetchMock.mock.calls[0][1]?.body))).toEqual(SPATIAL_ANCHOR);

    const state = useCadStore.getState();
    // The stored value is the one the kernel echoed back, not the optimistic local copy.
    expect(state.spatialAnchors).toEqual([stored]);
    expect(state.anchorsSyncError).toBeNull();
    expect(state.lastError).toBeNull();
  });

  it("surfaces a 409 conflict without appending a phantom local anchor", async () => {
    useCadStore.setState({ spatialAnchors: [SPATIAL_ANCHOR] });
    const fetchMock = vi.fn<FetchLike>(async () =>
      jsonResponse({ error: "Anchor '@SpatialAnchor_01' already exists" }, 409)
    );
    vi.stubGlobal("fetch", fetchMock);

    await useCadStore.getState().addSpatialAnchor(SPATIAL_ANCHOR);

    const state = useCadStore.getState();
    expect(state.spatialAnchors).toHaveLength(1);
    expect(state.spatialAnchors[0].anchor_id).toBe("@SpatialAnchor_01");
    expect(state.anchorsSyncError).toContain("409");
    expect(state.anchorsSyncError).toContain("@SpatialAnchor_01");
  });

  it("GETs anchors on refresh and merges idempotently by anchor_id", async () => {
    const second: SpatialAnchorContract = { ...SPATIAL_ANCHOR, anchor_id: "@SpatialAnchor_02" };
    const fetchMock = vi.fn<FetchLike>(async () =>
      jsonResponse({ anchors: [SPATIAL_ANCHOR, second], count: 2 })
    );
    vi.stubGlobal("fetch", fetchMock);

    await useCadStore.getState().refreshSpatialAnchors();
    let state = useCadStore.getState();
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/anchors`);
    expect(fetchMock.mock.calls[0][1]?.method ?? "GET").toBe("GET");
    expect(state.spatialAnchors.map((a) => a.anchor_id)).toEqual([
      "@SpatialAnchor_01",
      "@SpatialAnchor_02",
    ]);
    expect(state.anchorsSyncError).toBeNull();

    // A second refresh must not duplicate by identity.
    await useCadStore.getState().refreshSpatialAnchors();
    state = useCadStore.getState();
    expect(state.spatialAnchors.map((a) => a.anchor_id)).toEqual([
      "@SpatialAnchor_01",
      "@SpatialAnchor_02",
    ]);
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });

  it("never touches the network for anchors in mock mode", async () => {
    seedMockWorkbenchStore();
    const fetchSpy = vi.fn<FetchLike>();
    vi.stubGlobal("fetch", fetchSpy);

    await useCadStore.getState().addSpatialAnchor(SPATIAL_ANCHOR);
    await useCadStore.getState().refreshSpatialAnchors();
    await useCadStore.getState().removeSpatialAnchor(SPATIAL_ANCHOR.anchor_id);

    expect(fetchSpy).not.toHaveBeenCalled();
    const state = useCadStore.getState();
    expect(state.anchorsSyncError).toBeNull();
    expect(state.spatialAnchors).toHaveLength(0);
  });

  it("surfaces refresh failures instead of pretending the list is current", async () => {
    const fetchMock = vi.fn<FetchLike>(async () => {
      throw new Error("ECONNREFUSED 127.0.0.1:7878");
    });
    vi.stubGlobal("fetch", fetchMock);

    await useCadStore.getState().refreshSpatialAnchors();

    const state = useCadStore.getState();
    expect(state.anchorsSyncError).toContain("ECONNREFUSED");
    expect(state.spatialAnchors).toHaveLength(0);
  });
});

// ---------------------------------------------------------------------------
// AutoParamPanel component
// ---------------------------------------------------------------------------

describe("AutoParamPanel", () => {
  beforeEach(() => {
    seedMockWorkbenchStore();
  });

  it("renders one slider per parameter with formatted values and tolerances", () => {
    render(React.createElement(AutoParamPanel));

    expect(screen.getAllByRole("slider")).toHaveLength(5);
    expect(screen.getByText("5 params")).toBeTruthy();
    expect(screen.getByText("Valve Body")).toBeTruthy();
    expect(screen.getByText("Main Bore (H7)")).toBeTruthy();
    expect(screen.getByText("Finishing")).toBeTruthy();
    expect(screen.getByText("120.00 mm")).toBeTruthy();
    expect(screen.getByText("24.00 mm")).toBeTruthy();
    expect(screen.getByText("±0.021")).toBeTruthy();
    expect(screen.getByTestId("param-slider-body_length")).toBeTruthy();
  });

  it("editing a parameter updates the store and triggers the recompute flag", () => {
    render(React.createElement(AutoParamPanel));
    const revisionBefore = useCadStore.getState().geometryRevision;

    fireEvent.change(screen.getByTestId("param-slider-body_length"), {
      target: { value: "155" },
    });
    const after = useCadStore.getState();

    expect(after.parameters.find((p) => p.name === "body_length")?.value).toBe(155);
    expect(after.sourceCode).toContain("155.000mm");
    expect(after.steps[0].volume_after_mm3).toBeCloseTo(620000, 6);
    expect(after.geometryRevision).toBe(revisionBefore + 1);
    expect(after.pendingBackendSync).toBe(false);
    expect(screen.getByText("155.00 mm")).toBeTruthy();
  });
});

// ---------------------------------------------------------------------------
// MOCK DATA badge
// ---------------------------------------------------------------------------

describe("MockDataBadge", () => {
  it("renders a visible MOCK DATA marker in mock mode", () => {
    seedMockWorkbenchStore();
    render(React.createElement(MockDataBadge));

    const badge = screen.getByTestId("mock-data-badge");
    expect(badge.textContent).toBe("MOCK DATA");
    expect(badge.getAttribute("title")).toContain("fabricated");
  });

  it("disappears when the store leaves mock mode", () => {
    seedMockWorkbenchStore();
    render(React.createElement(MockDataBadge));
    expect(screen.queryByTestId("mock-data-badge")).not.toBeNull();

    act(() => {
      useCadStore.setState({ mockMode: false });
    });

    expect(screen.queryByTestId("mock-data-badge")).toBeNull();
  });
});

// ---------------------------------------------------------------------------
// Binary mesh IPC client
// ---------------------------------------------------------------------------

describe("backendClient mesh IPC", () => {
  it("decodes the 64-byte header and every zero-copy array", () => {
    const buffer = buildMeshPacket();
    const mesh = decodeMeshPacket(buffer);

    expect(mesh.header.magic).toBe(AETHER_MESH_MAGIC);
    expect(mesh.header.version).toBe(1);
    expect(mesh.header.stepIndex).toBe(2);
    expect(mesh.header.vertexCount).toBe(3);
    expect(mesh.header.indexCount).toBe(3);
    expect(mesh.header.triangleCount).toBe(1);
    expect(mesh.header.edgePolylineFloatCount).toBe(7);
    expect(mesh.header.hasGhostMesh).toBe(false);
    expect(mesh.header.volumeAfterMm3).toBeCloseTo(12345.5, 9);
    expect(mesh.header.volumeDeltaMm3).toBeCloseTo(-240.25, 9);
    expect(Array.from(mesh.positions)).toEqual([0, 0, 0, 10, 0, 0, 0, 10, 0]);
    expect(Array.from(mesh.normals)).toEqual([0, 0, 1, 0, 0, 1, 0, 0, 1]);
    expect(Array.from(mesh.distToIntersection)).toEqual([1, 1, 1]);
    expect(Array.from(mesh.indices)).toEqual([0, 1, 2]);
    expect(Array.from(mesh.triangleFaceIds)).toEqual([42]);
    expect(mesh.edgePolylines).toHaveLength(7);
    expect(mesh.ghost).toBeNull();
    expect(mesh.trailingBytes).toBe(0);
    // Zero-copy: typed arrays must alias the received ArrayBuffer.
    expect(mesh.positions.buffer).toBe(buffer);
  });

  it("decodes the optional ghost tool mesh", () => {
    const mesh = decodeMeshPacket(buildMeshPacket({ ghost: true }));
    expect(mesh.header.hasGhostMesh).toBe(true);
    expect(mesh.header.ghostVertexCount).toBe(2);
    expect(mesh.header.ghostIndexCount).toBe(3);
    expect(mesh.ghost).not.toBeNull();
    expect(mesh.ghost?.positions).toHaveLength(6);
    expect(Array.from(mesh.ghost?.indices ?? [])).toEqual([0, 1, 2]);
  });

  it("rejects short, mis-magicked and truncated packets", () => {
    expect(() => decodeMeshPacket(new ArrayBuffer(MESH_HEADER_BYTES - 1))).toThrow(
      BinaryMeshProtocolError
    );
    expect(() => decodeMeshPacket(new ArrayBuffer(MESH_HEADER_BYTES - 1))).toThrow(
      /at least 64/
    );

    const badMagic = buildMeshPacket();
    new DataView(badMagic).setUint32(0, 0xdeadbeef, true);
    expect(() => decodeMeshPacket(badMagic)).toThrow(/Bad mesh packet magic/);

    const full = buildMeshPacket();
    const truncated = full.slice(0, full.byteLength - 8);
    expect(() => decodeMeshPacket(truncated)).toThrow(/truncated/);
  });

  it("fetches /api/snapshot/:i/binary and decodes it", async () => {
    const fetchMock = vi.fn<FetchLike>(async () => binaryResponse(buildMeshPacket()));
    const client = createBackendClient(DEFAULT_BACKEND_URL, fetchMock);

    const mesh = await client.fetchSnapshotMesh(3);

    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/snapshot/3/binary`);
    expect(mesh.header.stepIndex).toBe(2);
    await expect(client.fetchSnapshotMesh(-1)).rejects.toBeInstanceOf(RangeError);
  });
});

// ---------------------------------------------------------------------------
// Binary mesh streaming into the viewport
// ---------------------------------------------------------------------------

describe("binary mesh streaming", () => {
  it("fetches, decodes and stores the packet for the requested step", async () => {
    seedLiveWorkbenchStore();
    const packet = buildMeshPacket({ ghost: true });
    const fetchMock = vi.fn<FetchLike>(async () => binaryResponse(packet));
    vi.stubGlobal("fetch", fetchMock);

    await useCadStore.getState().loadBinaryMeshForStep(1);

    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/snapshot/1/binary`);
    expect(fetchMock.mock.calls[0][1]).toEqual({ method: "GET" });

    const state = useCadStore.getState();
    expect(state.meshLoading).toBe(false);
    expect(state.meshLoadError).toBeNull();
    expect(state.activeDecodedMeshStepIndex).toBe(1);
    const decoded = state.activeDecodedMesh;
    expect(decoded).not.toBeNull();
    expect(decoded?.header.stepIndex).toBe(2);
    expect(Array.from(decoded?.positions ?? [])).toEqual([0, 0, 0, 10, 0, 0, 0, 10, 0]);
    expect(Array.from(decoded?.triangleFaceIds ?? [])).toEqual([42]);
    expect(decoded?.ghost).not.toBeNull();
    expect(Array.from(decoded?.ghost?.positions ?? [])).toEqual([0, 0, 0, 1, 0, 0]);
    // Zero-copy: the decoded arrays still alias the received network buffer.
    expect(decoded?.positions.buffer).toBe(packet);
  });

  it("falls back to the JSON tessellation when the binary fetch fails", async () => {
    seedLiveWorkbenchStore();
    const fixture = createMockWorkbenchData();
    useCadStore.setState({ steps: fixture.steps.slice(0, 2), activeStepIndex: 0 });
    const fetchMock = vi.fn<FetchLike>(async () => {
      throw new Error("ECONNREFUSED 127.0.0.1:7878");
    });
    vi.stubGlobal("fetch", fetchMock);

    await useCadStore.getState().loadBinaryMeshForStep(0);

    const state = useCadStore.getState();
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(state.meshLoading).toBe(false);
    expect(state.activeDecodedMesh).toBeNull();
    expect(state.activeDecodedMeshStepIndex).toBeNull();
    expect(state.meshLoadError).toContain("ECONNREFUSED");

    // The viewport resolves the render source from what is actually available:
    // no binary packet -> the JSON payload of the active step is still rendered.
    const source = resolveMeshSource(state.steps[0], state.activeDecodedMesh);
    expect(source).not.toBeNull();
    expect(source?.origin).toBe("json");
    expect(source?.main.positions).toBe(state.steps[0].main_solid_mesh.positions);
    expect((source?.main.positions ?? []).length).toBeGreaterThan(0);
    expect(source?.main.indices).toBe(state.steps[0].main_solid_mesh.indices);
  });

  it("prefers the decoded binary arrays over the JSON payload once loaded", async () => {
    const fixture = createMockWorkbenchData();
    const decoded = decodeMeshPacket(buildMeshPacket());
    const source = resolveMeshSource(fixture.steps[0], decoded);

    expect(source?.origin).toBe("binary");
    expect(source?.main.positions).toBe(decoded.positions);
    expect(source?.ghost).toBeNull();
  });

  it("never touches the network for binary meshes in mock mode", async () => {
    seedMockWorkbenchStore();
    const fetchSpy = vi.fn<FetchLike>();
    vi.stubGlobal("fetch", fetchSpy);

    await useCadStore.getState().loadBinaryMeshForStep(0);

    expect(fetchSpy).not.toHaveBeenCalled();
    const state = useCadStore.getState();
    expect(state.activeDecodedMesh).toBeNull();
    expect(state.meshLoading).toBe(false);
    expect(state.meshLoadError).toBeNull();
    // Mock mode still renders the deterministic JSON tessellation.
    expect(resolveMeshSource(state.steps[0], null)?.origin).toBe("json");
  });

  it("scales growth without mutating the received zero-copy buffers", () => {
    const positions = new Float32Array([1, 2, 3, 4, 5, 6]);
    const scaled = scalePositionsForGrowth(positions, 0.5);
    expect(Array.from(scaled as Float32Array)).toEqual([1, 2, 1.5, 4, 5, 3]);
    // The array owned by the binary packet must stay untouched.
    expect(Array.from(positions)).toEqual([1, 2, 3, 4, 5, 6]);
    // At the end state no copy is made at all.
    expect(scalePositionsForGrowth(positions, 1)).toBe(positions);
  });

  it("releases previous-step three.js resources exactly once", () => {
    const registry = createDisposalRegistry();
    const geometry = { dispose: vi.fn() };
    const material = { dispose: vi.fn() };
    registry.track(geometry);
    registry.track(material);

    expect(registry.disposeAll()).toBe(2);
    expect(geometry.dispose).toHaveBeenCalledTimes(1);
    expect(material.dispose).toHaveBeenCalledTimes(1);
    // A second cleanup (React strict-mode double invoke) must not double-dispose.
    expect(registry.disposeAll()).toBe(0);
    expect(geometry.dispose).toHaveBeenCalledTimes(1);
  });
});

// ---------------------------------------------------------------------------
// Typed backend client
// ---------------------------------------------------------------------------

describe("backendClient HTTP surface", () => {
  it("returns kernel identity from /api/health", async () => {
    const fetchMock = vi.fn<FetchLike>(async () =>
      jsonResponse({ status: "ok", kernel: "AETHER-KERNEL-L6" })
    );
    const client = createBackendClient("http://127.0.0.1:7878/", fetchMock);

    const health = await client.health();

    expect(health).toEqual({ status: "ok", kernel: "AETHER-KERNEL-L6" });
    expect(fetchMock.mock.calls[0][0]).toBe("http://127.0.0.1:7878/api/health");
    expect(fetchMock.mock.calls[0][1]).toEqual({ method: "GET" });
  });

  it("POSTs source_code to /api/evaluate and normalizes parameters", async () => {
    const fetchMock = vi.fn<FetchLike>(async () =>
      jsonResponse({ snapshots: [{ step_index: 0 }], parameters: [] })
    );
    const client = createBackendClient(DEFAULT_BACKEND_URL, fetchMock);

    const result = await client.evaluate("let b = box(dx = 20.0mm);");

    expect(result.snapshots).toHaveLength(1);
    expect(result.parameters).toEqual([]);
    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/evaluate`);
    expect(fetchMock.mock.calls[0][1]?.method).toBe("POST");
    expect(JSON.parse(String(fetchMock.mock.calls[0][1]?.body))).toEqual({
      source_code: "let b = box(dx = 20.0mm);",
    });
  });

  it("turns HTTP failures into BackendError with the status code", async () => {
    const fetchMock = vi.fn<FetchLike>(async () =>
      jsonResponse({ error: "kernel booting" }, 503)
    );
    const client = createBackendClient(DEFAULT_BACKEND_URL, fetchMock);

    const error = await client.health().catch((caught: unknown) => caught);

    expect(error).toBeInstanceOf(BackendError);
    expect((error as BackendError).status).toBe(503);
    expect((error as BackendError).message).toContain("503");
    expect((error as BackendError).message).toContain("kernel booting");
  });

  it("wraps transport failures and invalid payloads", async () => {
    const offline = vi.fn<FetchLike>(async () => {
      throw new Error("ECONNREFUSED");
    });
    const offlineError = await createBackendClient(undefined, offline)
      .health()
      .catch((caught: unknown) => caught);
    expect(offlineError).toBeInstanceOf(BackendError);
    expect((offlineError as BackendError).message).toContain("Cannot reach");

    const invalid = vi.fn<FetchLike>(async () => jsonResponse({ unexpected: true }));
    await expect(createBackendClient(DEFAULT_BACKEND_URL, invalid).evaluate("x")).rejects.toThrow(
      /snapshots/
    );
  });

  it("exports manufacturing files with the right filename and content type", async () => {
    const fetchMock = vi.fn<FetchLike>(async () =>
      textResponse("ISO-10303-21;", "text/plain")
    );
    const client = createBackendClient(DEFAULT_BACKEND_URL, fetchMock);

    const exported = await client.exportManufacturing("stp", "Wing");

    expect(exported.filename).toBe("Wing_stp.stp");
    expect(exported.content).toBe("ISO-10303-21;");
    expect(exported.contentType).toBe("text/plain");
    expect(fetchMock.mock.calls[0][0]).toBe(`${DEFAULT_BACKEND_URL}/api/export/stp`);
    expect(JSON.parse(String(fetchMock.mock.calls[0][1]?.body))).toEqual({
      part_name: "Wing",
    });
  });
});
