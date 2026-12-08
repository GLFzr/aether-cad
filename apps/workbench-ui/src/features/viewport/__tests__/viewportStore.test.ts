/**
 * viewportStore tests: chrome defaults, display-style cycling, section actions,
 * HUD stats/warnings and the selection mirror.
 */

import { beforeEach, describe, expect, it } from "vitest";
import {
  DEFAULT_VIEWPORT_STATE,
  nextDisplayStyle,
  nextSectionAxisOrder,
  resetViewportStore,
  useViewportStore,
} from "../../../store/viewportStore";

describe("viewportStore", () => {
  beforeEach(() => {
    resetViewportStore();
  });

  it("starts from the documented defaults", () => {
    const state = useViewportStore.getState();
    expect(state.displayStyle).toBe("shaded");
    expect(state.projection).toBe("perspective");
    expect(state.viewLabel).toBe("iso");
    expect(state.showViewCube).toBe(true);
    expect(state.showGrid).toBe(true);
    expect(state.tool).toBe("select");
    expect(state.section).toEqual({ enabled: false, axis: "z", value: 50, flipped: false });
    expect(state.selectionStats).toEqual({ faces: 0, edges: 0 });
    expect(state.webglAvailable).toBe(true);
    expect(state.meshWarnings).toEqual([]);
  });

  it("cycles display styles in W order and wraps", () => {
    expect(nextDisplayStyle("shaded")).toBe("shaded-edges");
    expect(nextDisplayStyle("shaded-edges")).toBe("wireframe");
    expect(nextDisplayStyle("wireframe")).toBe("transparent");
    expect(nextDisplayStyle("transparent")).toBe("shaded");

    expect(useViewportStore.getState().cycleDisplayStyle()).toBe("shaded-edges");
    useViewportStore.getState().cycleDisplayStyle();
    useViewportStore.getState().cycleDisplayStyle();
    useViewportStore.getState().cycleDisplayStyle();
    expect(useViewportStore.getState().displayStyle).toBe("shaded");
  });

  it("owns the section state (toggle / flip / axis order)", () => {
    expect(nextSectionAxisOrder("z")).toBe("x");
    expect(nextSectionAxisOrder("x")).toBe("y");
    expect(nextSectionAxisOrder("y")).toBe("z");

    const store = useViewportStore.getState();
    expect(store.toggleSection()).toBe(true);
    expect(useViewportStore.getState().section.enabled).toBe(true);
    store.setSection({ value: 12.5, flipped: true });
    expect(useViewportStore.getState().section.value).toBe(12.5);
    expect(useViewportStore.getState().section.flipped).toBe(true);
    expect(useViewportStore.getState().cycleSectionAxis()).toBe("x");
    expect(useViewportStore.getState().section.axis).toBe("x");
  });

  it("merges sampled stats and ignores identical samples", () => {
    const store = useViewportStore.getState();
    store.setStats({ triangles: 1200, frameMs: 8.5 });
    expect(useViewportStore.getState().stats).toMatchObject({ triangles: 1200, frameMs: 8.5 });

    const before = useViewportStore.getState().stats;
    store.setStats({ triangles: 1200, frameMs: 8.5 });
    expect(useViewportStore.getState().stats).toBe(before);

    store.setStats({ frameMs: 9.75 });
    expect(useViewportStore.getState().stats.triangles).toBe(1200);
    expect(useViewportStore.getState().stats.frameMs).toBe(9.75);
  });

  it("deduplicates warnings and replaces them atomically", () => {
    const store = useViewportStore.getState();
    store.addMeshWarning("网格未含");
    store.addMeshWarning("网格未含");
    store.addMeshWarning("剖切近似");
    expect(useViewportStore.getState().meshWarnings).toEqual(["网格未含", "剖切近似"]);

    store.setMeshWarnings(["A", "B"]);
    expect(useViewportStore.getState().meshWarnings).toEqual(["A", "B"]);
    store.setMeshWarnings(["A", "B"]);
    expect(useViewportStore.getState().meshWarnings).toEqual(["A", "B"]);
  });

  it("mirrors face/edge selection into selectionStats", () => {
    const store = useViewportStore.getState();
    store.setSelectedFaceIds([3, 4]);
    expect(useViewportStore.getState().selectionStats).toEqual({ faces: 2, edges: 0 });
    store.setSelectedEdgeIds([9]);
    expect(useViewportStore.getState().selectionStats).toEqual({ faces: 2, edges: 1 });
    store.setSelectedFaceIds([]);
    expect(useViewportStore.getState().selectionStats).toEqual({ faces: 0, edges: 1 });
  });

  it("keeps measurements bounded and resettable", () => {
    const store = useViewportStore.getState();
    for (let index = 0; index < 60; index += 1) {
      store.addMeasurement({
        id: `m${index}`,
        kind: "distance",
        points: [
          [0, 0, 0],
          [index, 0, 0],
        ],
        label: `${index}`,
      });
    }
    expect(useViewportStore.getState().measurements.length).toBe(50);
    store.clearMeasurements();
    expect(useViewportStore.getState().measurements).toHaveLength(0);
  });

  it("resets to the documented default state", () => {
    const store = useViewportStore.getState();
    store.setDisplayStyle("wireframe");
    store.toggleViewCube();
    store.reset();
    expect(useViewportStore.getState()).toMatchObject(DEFAULT_VIEWPORT_STATE);
    expect(useViewportStore.getState().displayStyle).toBe("shaded");
    expect(useViewportStore.getState().showViewCube).toBe(true);
  });
});
