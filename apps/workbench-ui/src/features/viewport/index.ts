/**
 * AETHER-CAD · Viewport feature barrel (WP-G3)
 * ============================================================================
 * Single import surface for the shell (G1) and the command layer (G2):
 *
 *   import { Viewport3D, viewportCommands } from
 *     "./features/viewport";
 *
 * Integration contract (plan §5 WP-G3 + REPORT §8):
 *  - `<Viewport3D />` owns its container; mount it in the centre panel with a
 *    definite height (it fills `100%`).
 *  - `viewportCommands` / `runViewportCommand` are the command-table entry
 *    points for the G2 registry and ⌘K palette.
 *  - `useViewportStore` is the viewport chrome state; `cadStore` stays the
 *    mesh/selection source of truth.
 * ============================================================================
 */

export { Viewport3D, resolveDocumentTheme, isEditableTarget } from "./Viewport3D";
export type { Viewport3DProps } from "./Viewport3D";
export { ViewportHUD } from "./ViewportHUD";
export type { ViewportHUDProps } from "./ViewportHUD";
export { ViewCube } from "./ViewCube";
export type { ViewCubeProps } from "./ViewCube";
export {
  viewportCommands,
  VIEWPORT_COMMAND_LIST,
  runViewportCommand,
  registerViewportCommandHandlers,
  hasViewportCommandHandlers,
  matchViewportKey,
  contextMenuItems,
} from "./viewportCommands";
export type {
  ViewportCommandHandlers,
  ViewportKeyEventLike,
} from "./viewportCommands";
export {
  createViewportHostApi,
  createViewportHostFilterApi,
  fromHostDisplayStyle,
  toHostDisplayStyle,
} from "./hostAdapter";
export type {
  HostDisplayStyle,
  ViewportHostApi,
  ViewportHostFilterApi,
} from "./hostAdapter";
export { useViewportStore, resetViewportStore, DEFAULT_VIEWPORT_STATE } from "../../store/viewportStore";
export type { ViewportState } from "../../store/viewportStore";
export * from "./types";
