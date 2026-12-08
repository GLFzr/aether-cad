/**
 * AETHER-CAD · Viewport engine barrel (WP-G3)
 * ============================================================================
 * Import the engine from here: `import { ViewportEngine, SceneManager, ... }
 * from "../features/viewport/engine"`.
 * ============================================================================
 */

export { SceneManager } from "./SceneManager";
export type { SceneManagerOptions } from "./SceneManager";
export {
  acquireSharedSceneManager,
  releaseSharedSceneManager,
  getSharedSceneManager,
  getSharedRendererFactoryCalls,
  resetSharedSceneManagerForTests,
} from "./sharedSceneManager";
export type { SharedSceneManagerOptions } from "./sharedSceneManager";
export {
  CameraController,
} from "./CameraController";
export { CAMERA_ANIMATION_MS } from "../../../lib/viewportMath";
export type {
  CameraControllerOptions,
  CameraInfo,
  CameraSnapshot,
  TransitionOptions,
} from "./CameraController";
export { Picker, buildFaceCentroids, pointToSegmentDistance } from "./Picker";
export type {
  PickTarget,
  FaceHit,
  EdgeHit,
  PickResult,
  PickOptions,
  BoxSelection,
  ScreenRect,
  NdcPoint,
} from "./Picker";
export {
  createMaterialSet,
  applyDisplayStyleToSet,
  applyThemeToSet,
  resolveDisplayStyleSpec,
  materialPalette,
  legacyZebraMapping,
  createFaceSubsetGeometry,
  createEdgeSubsetGeometry,
  createEdgesGeometryFallback,
} from "./Materials";
export type {
  DisplayStyleSpec,
  MaterialPalette,
  ViewportMaterialSet,
} from "./Materials";
export {
  ClippingController,
  computeClippingPlane,
  isPointClipped,
  nextSectionAxis,
  SECTION_AXIS_LABELS,
  SECTION_DISCLAIMER,
  SECTION_DISCLAIMER_DETAIL,
} from "./Clipping";
export { Overlays } from "./Overlays";
export type { OverlayAnchorMarker } from "./Overlays";
export { ToolRegistry, TOOL_DEFINITIONS } from "./ToolRegistry";
export type { ToolDefinition } from "./ToolRegistry";
export { ViewportEngine } from "./ViewportEngine";
export type {
  ViewportEngineCallbacks,
  ViewportEngineOptions,
  ViewportMeshInput,
} from "./ViewportEngine";
export {
  browserFrameScheduler,
  createDefaultRendererFactory,
  nowMs,
} from "./types";
export type {
  FrameListener,
  FrameScheduler,
  RendererFactory,
  RendererLike,
  SceneSize,
} from "./types";
