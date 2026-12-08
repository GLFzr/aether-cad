/** G2 command-host adapter tests: vocabulary mapping + real engine/store wiring. */

import { beforeEach, describe, expect, it, vi } from "vitest";
import { resetViewportStore, useViewportStore } from "../../../store/viewportStore";
import { createViewportHostApi, createViewportHostFilterApi, fromHostDisplayStyle, toHostDisplayStyle } from "../hostAdapter";
import { ViewportEngine } from "../engine/ViewportEngine";
import { resetSharedSceneManagerForTests } from "../engine/sharedSceneManager";
import { createContainer, createFakeRenderer, createManualScheduler } from "../engine/__tests__/testDoubles";

describe("viewport host adapter (G2 integration)", () => {
  beforeEach(() => {
    resetViewportStore();
    resetSharedSceneManagerForTests();
    document.body.innerHTML = "";
  });

  function setup() {
    const container = createContainer();
    const engine = new ViewportEngine({
      container,
      rendererFactory: () => createFakeRenderer(),
      scheduler: createManualScheduler().scheduler,
      shareSceneManager: false,
    });
    return { engine, api: createViewportHostApi(engine), filterApi: createViewportHostFilterApi(engine) };
  }

  it("maps the two display-style vocabularies both ways", () => {
    expect(toHostDisplayStyle("shaded-edges")).toBe("edges");
    expect(toHostDisplayStyle("wireframe")).toBe("wire");
    expect(fromHostDisplayStyle("edges")).toBe("shaded-edges");
    expect(fromHostDisplayStyle("wire")).toBe("wireframe");
    for (const style of ["shaded", "edges", "wire", "transparent"] as const) {
      expect(toHostDisplayStyle(fromHostDisplayStyle(style))).toBe(style);
    }
  });

  it("drives the real engine and viewport store", () => {
    const { engine, api, filterApi } = setup();

    api.setDisplayStyle("wire");
    expect(useViewportStore.getState().displayStyle).toBe("wireframe");
    expect(engine.getDisplayStyle()).toBe("wireframe");

    api.setSection(true);
    expect(useViewportStore.getState().section.enabled).toBe(true);
    expect(engine.getSection().enabled).toBe(true);

    api.flipSection();
    expect(engine.getSection().flipped).toBe(true);

    api.startMeasure();
    expect(engine.getTool()).toBe("measure");
    expect(useViewportStore.getState().tool).toBe("measure");

    api.setViewCubeVisible(false);
    expect(useViewportStore.getState().showViewCube).toBe(false);

    filterApi.setPickingFilter("edge");
    expect(engine.getSelectionFilter()).toBe("edge");
    expect(filterApi.getPickingFilter()).toBe("edge");

    const state = api.getState();
    expect(state.displayStyle).toBe("wire");
    expect(state.sectionEnabled).toBe(true);
    expect(state.viewCubeVisible).toBe(false);

    engine.dispose();
  });

  it("exposes the standard views and reset without throwing", () => {
    const { engine, api } = setup();
    api.setStandardView("front");
    expect(engine.cameraController.isAnimating).toBe(true);
    // Fast-forward the 180 ms transition deterministically.
    engine.cameraController.update(performance.now() + 10_000);
    expect(engine.getCameraInfo().view).toBe("front");
    api.resetView();
    api.fit();
    engine.dispose();
  });
});

describe("viewport host adapter · camera commands repaint (G3 review P1-N2)", () => {
  it("requests a frame after zooming (on-demand renderer would otherwise stay stale)", () => {
    resetViewportStore();
    resetSharedSceneManagerForTests();
    document.body.innerHTML = "";
    const container = createContainer();
    const engine = new ViewportEngine({
      container,
      rendererFactory: () => createFakeRenderer(),
      scheduler: createManualScheduler().scheduler,
      shareSceneManager: false,
    });
    const invalidate = vi.spyOn(engine.manager, "invalidate");
    const api = createViewportHostApi(engine);
    api.zoomIn();
    api.zoomOut();
    expect(invalidate).toHaveBeenCalledTimes(2);
    engine.dispose();
  });
});
