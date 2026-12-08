/**
 * WP-G5 · InspectorPanel tests (jsdom)
 * ============================================================================
 * Covers: face metadata rendering, unknown-field honesty (no fake zeros), edge
 * metadata, multi-selection aggregate + row highlight seam, empty state, stale
 * selection ids, feature provenance with a degraded healing warning, mass
 * properties (AssumedDefault density, inertia unavailable reason, no mass
 * channel, evaluating skeleton), the params tab and a11y roles.
 */
import { afterEach, describe, expect, it } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { ConstructiveStepSnapshot } from "../../types/contracts";
import { useCadStore } from "../../store/cadStore";
import { seedMockWorkbenchStore } from "../../test/fixtures";
import { InspectorPanel } from "./InspectorPanel";
import { resetInspectorSelection, useInspectorSelectionStore } from "./store/selectionStore";
import { resetInspectorTab, useInspectorTabStore } from "./store/tabStore";
import {
  makeAnalyticMassSnapshot,
  makeEdge,
  makeFace,
  makeMassSnapshot,
  makeSnapshot,
} from "./fixtures";

interface SeedOptions {
  readonly steps?: ConstructiveStepSnapshot[];
  readonly activeStepIndex?: number;
  readonly selectedFaceIds?: number[];
  readonly selectedEdgeIds?: number[];
  readonly pendingBackendSync?: boolean;
}

function seedInspector(options: SeedOptions = {}): void {
  useCadStore.setState({
    steps: options.steps ?? [],
    activeStepIndex: options.activeStepIndex ?? 0,
    selectedFaceIds: options.selectedFaceIds ?? [],
    pendingBackendSync: options.pendingBackendSync ?? false,
    lastError: null,
  });
  useInspectorSelectionStore.setState({ selectedEdgeIds: options.selectedEdgeIds ?? [] });
}

afterEach(() => {
  resetInspectorSelection();
  resetInspectorTab();
  useCadStore.setState({ steps: [], activeStepIndex: 0, selectedFaceIds: [], pendingBackendSync: false });
});

describe("InspectorPanel · faces", () => {
  it("renders the full face metadata grid from the contract", () => {
    const face = makeFace({
      face_id: 12,
      surface_kind: "Cylinder",
      area_mm2: 412.7,
      centroid_mm: [10, 20, 30],
      normal: [0, 0, 1],
      bbox_min_mm: [0, 0, 0],
      bbox_max_mm: [40, 20, 10],
      provenance_feature: "main_servo_bore",
      is_inner_cavity: true,
      cylinder_radius_mm: 12,
    });
    seedInspector({
      steps: [makeSnapshot({ faces: [face], feature_name: "main_servo_bore" })],
      selectedFaceIds: [12],
    });

    render(<InspectorPanel />);
    const grid = screen.getByTestId("face-details");
    const text = grid.textContent ?? "";

    expect(text).toContain("面 F12");
    expect(text).toContain("圆柱面");
    expect(text).toContain("412.70 mm²");
    expect(text).toContain("X 10.00 · Y 20.00 · Z 30.00 mm");
    expect(text).toContain("X 0.000 · Y 0.000 · Z 1.000");
    expect(text).toContain("40.00 × 20.00 × 10.00 mm");
    expect(text).toContain("main_servo_bore");
    expect(text).toContain("12.00 mm");
    expect(text).toContain("是");
  });

  it("shows 不可用（原因） for zero/absent fields instead of fake zeros", () => {
    const face = makeFace({
      face_id: 2,
      surface_kind: "Cylinder",
      area_mm2: Number.NaN,
      normal: [0, 0, 0],
      cylinder_radius_mm: null,
    });
    seedInspector({
      steps: [makeSnapshot({ faces: [face] })],
      selectedFaceIds: [2],
    });

    render(<InspectorPanel />);
    const text = screen.getByTestId("face-details").textContent ?? "";

    expect(text).toContain("不可用（内核未返回该面面积）");
    expect(text).toContain("该曲面没有单一法向");
    expect(text).toContain("内核未返回圆柱半径");
    expect(text).not.toContain("0.00 mm²");
  });

  it("keeps an unknown surface kind raw instead of guessing a label", () => {
    const face = makeFace({ face_id: 5, surface_kind: "WeirdSurface" });
    seedInspector({
      steps: [makeSnapshot({ faces: [face] })],
      selectedFaceIds: [5],
    });

    render(<InspectorPanel />);
    expect(screen.getByTestId("face-details").textContent).toContain(
      "未知表面类型（WeirdSurface）"
    );
  });

  it("aggregates a multi-face selection and highlights a row through the store seam", () => {
    const faces = [
      makeFace({ face_id: 2, surface_kind: "Plane", area_mm2: 400, provenance_feature: "base" }),
      makeFace({
        face_id: 7,
        surface_kind: "Cylinder",
        area_mm2: 250.5,
        provenance_feature: "bore",
      }),
    ];
    seedInspector({
      steps: [makeSnapshot({ faces })],
      selectedFaceIds: [2, 7],
    });

    render(<InspectorPanel />);
    const summary = screen.getByTestId("selection-summary").textContent ?? "";
    expect(summary).toContain("2 个面");
    expect(summary).toContain("650.50 mm²");
    expect(summary).toContain("平面 ×1");
    expect(summary).toContain("圆柱面 ×1");

    fireEvent.click(screen.getByTestId("face-row-2"));
    expect(useCadStore.getState().selectedFaceIds).toEqual([7]);
  });

  it("reports stale selection ids as missing metadata", () => {
    seedInspector({
      steps: [makeSnapshot({ faces: [makeFace({ face_id: 2 })] })],
      selectedFaceIds: [99],
    });

    render(<InspectorPanel />);
    expect(screen.getByTestId("face-missing-rows").textContent).toContain("面 F99");
    expect(screen.getByTestId("face-missing-rows").textContent).toContain("不可用");
    expect(screen.getByTestId("selection-missing")).toBeTruthy();
  });
});

describe("InspectorPanel · edges", () => {
  it("renders edge metadata (length / midpoint / tangent / dihedral / convexity)", () => {
    const edge = makeEdge({
      edge_id: 5,
      length_mm: 120,
      midpoint_mm: [60, 0, 25],
      tangent: [1, 0, 0],
      dihedral_angle_deg: 90,
      convexity: "Concave",
      adjacent_face_ids: [2, 5],
    });
    seedInspector({
      steps: [makeSnapshot({ edges: [edge] })],
      selectedEdgeIds: [5],
    });

    render(<InspectorPanel />);
    const text = screen.getByTestId("edge-details").textContent ?? "";

    expect(text).toContain("边 E5");
    expect(text).toContain("120.00 mm");
    expect(text).toContain("X 60.00 · Y 0.00 · Z 25.00 mm");
    expect(text).toContain("X 1.000 · Y 0.000 · Z 0.000");
    expect(text).toContain("90.00°");
    expect(text).toContain("凹边");
    expect(text).toContain("F2 · F5");
    expect(screen.getByTestId("provenance-section").textContent).toContain(
      "边契约（EdgeMetadataContract）不含 provenance_feature"
    );
  });
});

describe("InspectorPanel · selection states", () => {
  it("shows the empty state when nothing is selected", () => {
    seedInspector({ steps: [makeSnapshot()] });
    render(<InspectorPanel />);

    expect(screen.getByText("未选择对象")).toBeTruthy();
    expect(
      screen.getByText("在视口中点选面/边，或从特征树选择。")
    ).toBeTruthy();
  });

  it("notes that the active snapshot is unavailable but still shows the mass skeleton", () => {
    seedInspector({ steps: [], selectedFaceIds: [3] });
    render(<InspectorPanel />);

    expect(screen.getByTestId("snapshot-unavailable")).toBeTruthy();
    expect(screen.getByTestId("mass-properties-skeleton")).toBeTruthy();
    expect(screen.getByText(/评估中/)).toBeTruthy();
  });

  it("shows the rebuild hint while pendingBackendSync is true", () => {
    seedInspector({ steps: [makeSnapshot()], selectedFaceIds: [2], pendingBackendSync: true });
    render(<InspectorPanel />);
    expect(screen.getByTestId("inspector-content").textContent).toContain("重建中");
  });
});

describe("InspectorPanel · provenance", () => {
  it("renders the matching step and the structured degraded warning", () => {
    const face = makeFace({
      face_id: 2,
      provenance_feature: "top_edge_fillet",
      surface_kind: "Plane",
    });
    const snapshot = makeSnapshot({
      feature_name: "top_edge_fillet",
      op_kind: "Fillet",
      source_span: {
        start_byte: 0,
        end_byte: 20,
        start_line: 24,
        start_col: 1,
        end_line: 24,
        end_col: 60,
      },
      volume_delta_mm3: -240,
      faces: [face],
      healing_warning: {
        feature_name: "top_edge_fillet",
        requested_value_mm: 2.5,
        fallback_value_mm: 7.5,
        reason: "邻面过窄",
        offending_edge_ids: [5],
        suggested_code_patch: "fillet 7.5",
      },
    });
    seedInspector({ steps: [snapshot], selectedFaceIds: [2] });

    render(<InspectorPanel />);
    const provenance = screen.getByTestId("provenance-top_edge_fillet").textContent ?? "";

    expect(provenance).toContain("圆角");
    expect(provenance).toContain("L24–24");
    expect(provenance).toContain("-240.00 mm³");
    expect(provenance).toContain("已降级");
    expect(provenance).toContain("邻面过窄");
    const degraded = within(screen.getByTestId("provenance-top_edge_fillet")).getByRole("status");
    expect(degraded.getAttribute("data-status")).toBe("degraded");
  });

  it("markes a provenance name with no matching step as unavailable", () => {
    const face = makeFace({ face_id: 4, provenance_feature: "orphan_feature" });
    seedInspector({
      steps: [makeSnapshot({ faces: [face], feature_name: "other_feature" })],
      selectedFaceIds: [4],
    });

    render(<InspectorPanel />);
    expect(screen.getByTestId("provenance-orphan_feature").textContent).toContain(
      "不可用（当前时间线中没有与该来源同名的特征步）"
    );
  });
});

describe("InspectorPanel · mass properties", () => {
  it("renders volume in mm³/cm³, mass, density and the AssumedDefault disclosure", () => {
    seedInspector({ steps: [makeMassSnapshot()] });
    render(<InspectorPanel />);

    const block = screen.getByTestId("mass-properties").textContent ?? "";
    expect(block).toContain("480000.00 mm³ · 480.000 cm³");
    expect(block).toContain("3.7680 kg");
    expect(block).toContain("7850 kg/m³");
    expect(block).toContain("假设默认 7850（未指定材料）");
    expect(block).toContain("B-Rep 边界积分");
    expect(screen.getByTestId("inertia-block").textContent).toContain("1.600e-2");
  });

  it("renders inertia=null as unavailable with the backend reason (never zero)", () => {
    seedInspector({ steps: [makeAnalyticMassSnapshot()] });
    render(<InspectorPanel />);

    const inertia = screen.getByTestId("inertia-block").textContent ?? "";
    expect(inertia).toContain("不可用（原因）");
    expect(inertia).toContain("no second-moment integrator");
    expect(inertia).not.toContain("0.000e+0");

    const accuracy = within(screen.getByTestId("inertia-block")).getByRole("status");
    expect(accuracy.getAttribute("data-status")).toBe("degraded");
    expect(screen.getByTestId("mass-value").textContent).toContain("3.7680 kg");
  });

  it("reports a missing mass channel instead of fabricating mass/density", () => {
    seedInspector({ steps: [makeSnapshot()] });
    render(<InspectorPanel />);

    expect(screen.getByTestId("mass-value").textContent).toContain("不可用（该快照未携带质量属性");
    expect(screen.getByTestId("density-value").textContent).toContain("不可用");
    expect(screen.getByTestId("mass-properties").textContent).toContain(
      "该快照没有 WP-D1 质量通道"
    );
  });
});

describe("InspectorPanel · shell integration and a11y", () => {
  it("renders the offline mock scenario without fabricating mass (real store path)", () => {
    // End-to-end against the shipped mock provider: step 2 carries a cylindrical
    // bore face, and its snapshot has NO WP-D1 mass channel — the panel must say
    // so instead of inventing a density/mass.
    seedMockWorkbenchStore();
    useCadStore.setState({ activeStepIndex: 1, selectedFaceIds: [7] });

    render(<InspectorPanel />);
    expect(screen.getByTestId("face-details").textContent).toContain("圆柱面");
    expect(screen.getByTestId("face-details").textContent).toContain("12.00 mm");
    expect(screen.getByTestId("face-details").textContent).toContain("main_servo_bore");
    expect(screen.getByTestId("mass-properties").textContent).toContain(
      "该快照没有 WP-D1 质量通道"
    );
    expect(screen.getByTestId("mass-value").textContent).toContain("不可用");
  });

  it("renders a params tab when a params slot is supplied", () => {
    seedInspector({ steps: [makeSnapshot()] });
    render(<InspectorPanel paramsSlot={<div data-testid="params-placeholder">参数占位</div>} />);

    const paramsTab = screen.getByRole("tab", { name: "参数" });
    const panel = screen
      .getByTestId("params-placeholder")
      .closest('[role="tabpanel"]') as HTMLElement;
    expect(panel.hasAttribute("hidden")).toBe(true);

    fireEvent.click(paramsTab);
    expect(panel.hasAttribute("hidden")).toBe(false);
  });

  it("opens the params sub-tab when the command layer requests it (W9 / A2-D2)", () => {
    // 「检查 > 参数」 used to only focus the right dock; the inspector's own
    // 属性/参数 sub-tab never changed, so an enabled menu item did nothing.
    seedInspector({ steps: [makeSnapshot()] });
    render(<InspectorPanel paramsSlot={<div data-testid="params-placeholder">参数占位</div>} />);
    const panel = screen
      .getByTestId("params-placeholder")
      .closest('[role="tabpanel"]') as HTMLElement;
    expect(panel.hasAttribute("hidden")).toBe(true);

    act(() => useInspectorTabStore.getState().requestTab("params"));

    expect(panel.hasAttribute("hidden")).toBe(false);
    expect(screen.getByRole("tab", { name: "参数" }).getAttribute("aria-selected")).toBe("true");
  });

  it("exposes section headings and role semantics for screen readers", () => {
    const face = makeFace({ face_id: 2 });
    seedInspector({
      steps: [makeSnapshot({ faces: [face] })],
      selectedFaceIds: [2],
    });

    render(<InspectorPanel />);
    expect(screen.getAllByRole("heading", { level: 3 }).length).toBeGreaterThanOrEqual(3);
    expect(within(screen.getByTestId("mass-properties")).getAllByRole("status").length).toBeGreaterThan(
      0
    );
    expect(screen.getByTestId("selection-summary")).toBeTruthy();
  });
});
