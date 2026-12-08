/**
 * ViewportEngine integration tests — the WP-G3 acceptance evidence:
 * one renderer for the whole lifecycle, mesh/selection/clipping wiring,
 * measurement overlays, leak-free dispose and shared-singleton reuse.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { getSharedRendererFactoryCalls, resetSharedSceneManagerForTests } from "../sharedSceneManager";
import { ViewportEngine } from "../ViewportEngine";
import {
  createContainer,
  createFakeRenderer,
  createManualScheduler,
  createQuadMeshSource,
} from "./testDoubles";

describe("ViewportEngine", () => {
  let container: HTMLDivElement;

  beforeEach(() => {
    container = createContainer();
    resetSharedSceneManagerForTests();
  });

  afterEach(() => {
    document.body.innerHTML = "";
    resetSharedSceneManagerForTests();
  });

  function setup(callbacks: ConstructorParameters<typeof ViewportEngine>[0]["callbacks"] = {}) {
    const renderer = createFakeRenderer();
    const factory = vi.fn(() => renderer);
    const manual = createManualScheduler();
    const engine = new ViewportEngine({
      container,
      rendererFactory: factory,
      scheduler: manual.scheduler,
      shareSceneManager: false,
      callbacks,
    });
    return { engine, renderer, factory, manual };
  }

  it("keeps RendererFactory calls at exactly 1 across hover/selection/style/section/projection/resize", () => {
    const hoveredFaces: Array<number | null> = [];
    const { engine, renderer, factory, manual } = setup({
      onHoverFace: (faceId) => hoveredFaces.push(faceId),
    });

    engine.setMesh({ source: createQuadMeshSource(), growthProgress: 1, showGhost: false });
    manual.flush(3);
    expect(factory).toHaveBeenCalledTimes(1);

    const canvas = container.querySelector("canvas") as HTMLCanvasElement;
    expect(canvas).not.toBeNull();

    // Hover: pointer events are coalesced into the frame loop.
    canvas.dispatchEvent(new MouseEvent("pointermove", { clientX: 200, clientY: 150, bubbles: true }));
    manual.flush(2);
    expect(hoveredFaces.some((faceId) => faceId !== null)).toBe(true);

    // Every UI-driven state change must reuse the same renderer.
    engine.setSelection([7]);
    engine.setDisplayStyle("wireframe");
    engine.setSection({ enabled: true, axis: "z", value: 0, flipped: false });
    engine.toggleProjection();
    engine.setSelectionFilter("face");
    engine.manager.handleResize(640, 480);
    manual.flush(6);

    engine.setSelection([]);
    engine.setDisplayStyle("shaded");
    engine.setProjection("perspective");
    engine.setSection({ enabled: false, axis: "z", value: 0, flipped: false });
    manual.flush(6);

    expect(factory).toHaveBeenCalledTimes(1);
    expect(renderer.renderCalls).toBeGreaterThan(1);
    expect(renderer.disposeCalls).toBe(0);

    engine.dispose();
    expect(renderer.disposeCalls).toBe(1);
    expect(container.querySelector("canvas")).toBeNull();
  });

  it("builds the solid, edge lines and ghost volume from the mesh source", () => {
    const { engine, manual } = setup();
    const source = createQuadMeshSource();
    const withGhost = { ...source, ghost: { ...source.main } };
    engine.setMesh({ source: withGhost, growthProgress: 1, showGhost: true });

    expect(engine.solidMesh).not.toBeNull();
    expect(engine.solidMesh?.geometry.getAttribute("position").count).toBe(4);
    expect(engine.manager.scene.getObjectByName("solid-edges")).toBeTruthy();
    expect(engine.manager.scene.getObjectByName("ghost-volume")).toBeTruthy();

    manual.flush(1);
    engine.dispose();
  });

  it("is idempotent for identical mesh updates and disposes geometry on rebuild", () => {
    const { engine, manual } = setup();
    const source = createQuadMeshSource();
    engine.setMesh({ source, growthProgress: 1, showGhost: false });
    const firstMesh = engine.solidMesh;
    engine.setMesh({ source, growthProgress: 1, showGhost: false });
    expect(engine.solidMesh).toBe(firstMesh);
    expect(engine.disposedResources).toBe(0);

    engine.setMesh({ source: createQuadMeshSource(), growthProgress: 0.5, showGhost: false });
    expect(engine.disposedResources).toBeGreaterThan(0);

    engine.setMesh({ source: null, growthProgress: 1, showGhost: false });
    expect(engine.solidMesh).toBeNull();
    engine.dispose();
    manual.flush(1);
  });

  it("highlights only the triangles of the selected face", () => {
    const { engine, manual } = setup();
    engine.setMesh({ source: createQuadMeshSource(), growthProgress: 1, showGhost: false });
    engine.setSelection([7]);
    manual.flush(1);

    const selection = engine.manager.scene.getObjectByName("selection-highlight") as
      | import("three").Mesh
      | undefined;
    expect(selection).toBeTruthy();
    expect(selection?.geometry.getAttribute("position").count).toBe(3);
    expect(selection?.visible).toBe(true);
    engine.dispose();
  });

  it("renders measurement annotations with the grid-precision caveat", () => {
    const { engine, manual } = setup();
    engine.setMesh({ source: createQuadMeshSource(), growthProgress: 1, showGhost: false });
    engine.addMeasurement({
      id: "m1",
      kind: "distance",
      points: [
        [-20, 0, 0],
        [20, 0, 0],
      ],
      valueMm: 40,
      label: "≈ 40.00 mm · 网格精度",
    });
    manual.flush(2);
    expect(engine.getMeasurements()).toHaveLength(1);
    const label = container.querySelector('[data-testid="viewport-measurement-label"]');
    expect(label?.textContent).toContain("网格精度");
    engine.clearMeasurements();
    expect(engine.getMeasurements()).toHaveLength(0);
    engine.dispose();
  });

  it("fits the camera to the first mesh and reports the fitted view", () => {
    const { engine, manual } = setup();
    engine.setMesh({ source: createQuadMeshSource(), growthProgress: 1, showGhost: false });
    manual.flush(1);
    const info = engine.getCameraInfo();
    expect(info.target[0]).toBeCloseTo(0, 3);
    expect(info.target[1]).toBeCloseTo(0, 3);
    expect(info.radius).toBeGreaterThan(0);

    engine.setStandardView("front");
    expect(engine.cameraController.isAnimating).toBe(true);
    // Complete the 180 ms transition deterministically (the engine uses the rAF
    // clock in production; the test fast-forwards the same clock).
    engine.cameraController.update(performance.now() + 10_000);
    expect(engine.getCameraInfo().view).toBe("front");
    engine.dispose();
  });

  it("wires escalation-free tool state and context data", () => {
    const { engine } = setup();
    engine.setTool("measure");
    expect(engine.getTool()).toBe("measure");
    expect(engine.cancelTool()).toBe(true);
    expect(engine.getTool()).toBe("select");

    const context = engine.getContextMenuContext();
    expect(context.displayStyle).toBe("shaded");
    expect(context.projection).toBe("perspective");
    expect(context.selectedFaceCount).toBe(0);
    engine.dispose();
  });

  it("reuses the shared SceneManager while mounted and recreates it after release", () => {
    const factory = vi.fn(() => createFakeRenderer());
    const manual = createManualScheduler();
    const first = new ViewportEngine({
      container,
      rendererFactory: factory,
      scheduler: manual.scheduler,
    });
    expect(getSharedRendererFactoryCalls()).toBe(1);
    expect(first.manager.webglAvailable).toBe(true);
    first.dispose();

    const secondContainer = createContainer();
    const second = new ViewportEngine({
      container: secondContainer,
      rendererFactory: factory,
      scheduler: manual.scheduler,
    });
    expect(getSharedRendererFactoryCalls()).toBe(2);
    second.dispose();
  });

  it("dispose is idempotent and removes all engine DOM", () => {
    const { engine, renderer } = setup();
    engine.dispose();
    engine.dispose();
    expect(renderer.disposeCalls).toBe(1);
    expect(container.querySelector('[data-testid="viewport-overlay-host"]')).toBeNull();
  });
});

describe("measurement semantics are distance-only (G3 review P1-N1)", () => {
  it("commits one distance for two points and never fabricates an angle record", () => {
    const localContainer = createContainer();
    const engine = new ViewportEngine({
      container: localContainer,
      rendererFactory: () => createFakeRenderer(),
      scheduler: createManualScheduler().scheduler,
      shareSceneManager: false,
    });
    const internals = engine as unknown as {
      measurePoints: number[][];
      finishMeasurement: () => void;
    };
    internals.measurePoints = [
      [0, 0, 0],
      [30, 0, 0],
    ];
    internals.finishMeasurement();
    const measurements = engine.getMeasurements();
    expect(measurements).toHaveLength(1);
    expect(measurements[0]?.kind).toBe("distance");
    expect(measurements[0]?.valueMm).toBeCloseTo(30, 6);

    // A three-point draft no longer produces an angle record: the UI promises
    // distance-only measurement (two points).
    internals.measurePoints = [
      [0, 0, 0],
      [30, 0, 0],
      [30, 30, 0],
    ];
    internals.finishMeasurement();
    expect(engine.getMeasurements()).toHaveLength(1);
    engine.dispose();
    localContainer.remove();
  });
});
