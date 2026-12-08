/**
 * AETHER-CAD · G2 command-host adapter (WP-G3 integration point)
 * ============================================================================
 * WP-G2 owns `src/commands/host.ts` with a `ViewportCommandApi` contract that
 * uses a slightly different vocabulary ("edges"/"wire" display styles) than the
 * viewport's internal four-mode table. This adapter is the single translation
 * point, so the shell only needs:
 *
 *   import { setCommandHost } from "../commands/host";
 *   import { createViewportHostApi } from "../features/viewport";
 *
 *   onReady={(engine) =>
 *     setCommandHost({
 *       viewport: engine ? createViewportHostApi(engine) : undefined,
 *       filter: engine ? createViewportHostFilterApi(engine) : undefined,
 *     })}
 *
 * Keeping the adapter here (instead of importing G2's module from the engine)
 * preserves the dependency direction: the feature knows about its own host
 * surface, the command layer stays free of three.js.
 * ============================================================================
 */

import { useViewportStore } from "../../store/viewportStore";
import type { ViewportEngine } from "./engine/ViewportEngine";
import type { DisplayStyle, StandardView } from "./types";

/** Display-style vocabulary of the G2 command host (`host.ts`). */
export type HostDisplayStyle = "shaded" | "edges" | "wire" | "transparent";

/** Mapping G3 → G2 vocabulary. */
export function toHostDisplayStyle(style: DisplayStyle): HostDisplayStyle {
  switch (style) {
    case "shaded":
      return "shaded";
    case "shaded-edges":
      return "edges";
    case "wireframe":
      return "wire";
    case "transparent":
      return "transparent";
  }
}

/** Mapping G2 → G3 vocabulary. */
export function fromHostDisplayStyle(style: HostDisplayStyle): DisplayStyle {
  switch (style) {
    case "shaded":
      return "shaded";
    case "edges":
      return "shaded-edges";
    case "wire":
      return "wireframe";
    case "transparent":
      return "transparent";
  }
}

/** Structural equivalent of G2's `ViewportCommandApi`. */
export interface ViewportHostApi {
  fit(): void;
  resetView(): void;
  setStandardView(view: StandardView): void;
  setDisplayStyle(style: HostDisplayStyle): void;
  setSection(enabled: boolean): void;
  toggleSection(): void;
  flipSection(): void;
  setViewCubeVisible(visible: boolean): void;
  /** Camera zoom helpers used by the command layer (`view.zoomIn` / `view.zoomOut`). */
  zoomIn(): void;
  zoomOut(): void;
  startMeasure(): void;
  getState(): {
    readonly displayStyle: HostDisplayStyle;
    readonly sectionEnabled: boolean;
    readonly viewCubeVisible: boolean;
  };
}

/** Structural equivalent of G2's `FilterCommandApi`. */
export interface ViewportHostFilterApi {
  setPickingFilter(filter: "face" | "edge"): void;
  getPickingFilter(): "face" | "edge";
}

/**
 * Build the command-host viewport API for a live engine.
 * Every method is honest: it either drives the real engine or changes the real
 * viewport store — no placeholder booleans.
 */
export function createViewportHostApi(engine: ViewportEngine): ViewportHostApi {
  return {
    fit: () => engine.fit(),
    resetView: () => engine.resetView(),
    setStandardView: (view) => {
      engine.setStandardView(view);
      useViewportStore.getState().setViewLabel(view);
    },
    setDisplayStyle: (style) => {
      useViewportStore.getState().setDisplayStyle(fromHostDisplayStyle(style));
      engine.setDisplayStyle(fromHostDisplayStyle(style));
    },
    setSection: (enabled) => {
      const store = useViewportStore.getState();
      store.setSection({ enabled });
      engine.setSection(useViewportStore.getState().section);
    },
    toggleSection: () => {
      useViewportStore.getState().toggleSection();
      engine.setSection(useViewportStore.getState().section);
    },
    flipSection: () => {
      useViewportStore.getState().flipSection();
      engine.setSection(useViewportStore.getState().section);
    },
    setViewCubeVisible: (visible) => useViewportStore.getState().setShowViewCube(visible),
    // Changing the camera is not enough: the scene renders on demand, so the
    // command path must request a frame (G3 review P1-N2).
    zoomIn: () => {
      engine.cameraController.zoomBy(0.8);
      engine.manager.invalidate();
    },
    zoomOut: () => {
      engine.cameraController.zoomBy(1.25);
      engine.manager.invalidate();
    },
    startMeasure: () => {
      engine.setTool("measure");
      useViewportStore.getState().setTool("measure");
    },
    getState: () => {
      const state = useViewportStore.getState();
      return {
        displayStyle: toHostDisplayStyle(state.displayStyle),
        sectionEnabled: state.section.enabled,
        viewCubeVisible: state.showViewCube,
      };
    },
  };
}

/** Build the G2 filter API (selection filter lives in the Picker/engine). */
export function createViewportHostFilterApi(engine: ViewportEngine): ViewportHostFilterApi {
  return {
    setPickingFilter: (filter) => {
      engine.setSelectionFilter(filter);
      useViewportStore.getState().setSelectionFilter(filter);
    },
    getPickingFilter: () =>
      useViewportStore.getState().selectionFilter === "edge" ? "edge" : "face",
  };
}

/** Map a G2 display style to the viewport label used by HUD tests. */
export function describeHostDisplayStyle(style: HostDisplayStyle): string {
  switch (style) {
    case "shaded":
      return "着色";
    case "edges":
      return "着色 + 边线";
    case "wire":
      return "线框";
    case "transparent":
      return "半透明";
  }
}
