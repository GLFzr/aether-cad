/**
 * AETHER-CAD · Viewport command table (WP-G3)
 * ============================================================================
 * One declarative table for every viewport command, shared by:
 *  - the in-component keyboard handler (`F`, `1..7`, `X`, `W`, `V`, `Esc`, …),
 *  - the HUD buttons / context menu,
 *  - WP-G2's command registry + ⌘K palette (it will import `viewportCommands`).
 *
 * The table works **without** a mounted viewport for store-level commands
 * (display style, projection, ViewCube toggle, grid, section state); commands
 * that need the engine (fit, standard views, selection) report `false` until a
 * viewport registers its handlers.
 * ============================================================================
 */

import {
  DISPLAY_STYLES,
  STANDARD_VIEW_LABELS_ZH,
  VIEWPORT_COPY,
  type DisplayStyle,
  type StandardView,
  type ViewportCommandDescriptor,
  type ViewportCommandId,
  type ViewportContextMenuContext,
  type ViewportContextMenuItem,
  type ViewportTool,
} from "./types";
import { nextDisplayStyle, useViewportStore } from "../../store/viewportStore";

/** Handlers a mounted viewport registers. All are optional except those needed. */
export interface ViewportCommandHandlers {
  readonly fit?: () => void;
  readonly setStandardView?: (view: StandardView) => void;
  readonly toggleSection?: () => void;
  readonly flipSection?: () => void;
  readonly cycleSectionAxis?: () => void;
  readonly setDisplayStyle?: (style: DisplayStyle) => void;
  readonly cycleDisplayStyle?: () => void;
  readonly toggleProjection?: () => void;
  readonly toggleViewCube?: () => void;
  readonly toggleGrid?: () => void;
  readonly setTool?: (tool: ViewportTool) => void;
  readonly cancelTool?: () => boolean;
  readonly clearSelection?: () => void;
}

let registeredHandlers: ViewportCommandHandlers | null = null;

/** Register the mounted viewport's implementation. Returns an unregister fn. */
export function registerViewportCommandHandlers(handlers: ViewportCommandHandlers): () => void {
  registeredHandlers = handlers;
  return () => {
    if (registeredHandlers === handlers) registeredHandlers = null;
  };
}

/** True when a viewport is mounted and owns the command handlers. */
export function hasViewportCommandHandlers(): boolean {
  return registeredHandlers !== null;
}

/* ==========================================================================
 * Command implementations (shared by the table and context menu)
 * ========================================================================== */

function actionFit(): boolean {
  if (!registeredHandlers?.fit) return false;
  registeredHandlers.fit();
  return true;
}

function actionStandardView(view: StandardView): boolean {
  if (registeredHandlers?.setStandardView) {
    registeredHandlers.setStandardView(view);
    return true;
  }
  return false;
}

function actionSetDisplay(style: DisplayStyle): boolean {
  if (registeredHandlers?.setDisplayStyle) {
    registeredHandlers.setDisplayStyle(style);
  } else {
    useViewportStore.getState().setDisplayStyle(style);
  }
  return true;
}

function actionNextDisplay(): boolean {
  if (registeredHandlers?.cycleDisplayStyle) {
    registeredHandlers.cycleDisplayStyle();
  } else {
    useViewportStore.getState().cycleDisplayStyle();
  }
  return true;
}

function actionToggleSection(): boolean {
  if (registeredHandlers?.toggleSection) {
    registeredHandlers.toggleSection();
  } else {
    useViewportStore.getState().toggleSection();
  }
  return true;
}

function actionFlipSection(): boolean {
  if (registeredHandlers?.flipSection) {
    registeredHandlers.flipSection();
  } else {
    useViewportStore.getState().flipSection();
  }
  return true;
}

function actionCycleSectionAxis(): boolean {
  if (registeredHandlers?.cycleSectionAxis) {
    registeredHandlers.cycleSectionAxis();
  } else {
    useViewportStore.getState().cycleSectionAxis();
  }
  return true;
}

function actionToggleProjection(): boolean {
  if (registeredHandlers?.toggleProjection) {
    registeredHandlers.toggleProjection();
  } else {
    useViewportStore.getState().toggleProjection();
  }
  return true;
}

function actionToggleViewCube(): boolean {
  if (registeredHandlers?.toggleViewCube) {
    registeredHandlers.toggleViewCube();
  } else {
    useViewportStore.getState().toggleViewCube();
  }
  return true;
}

function actionToggleGrid(): boolean {
  if (registeredHandlers?.toggleGrid) {
    registeredHandlers.toggleGrid();
  } else {
    useViewportStore.getState().toggleGrid();
  }
  return true;
}

function actionSetTool(tool: ViewportTool): boolean {
  if (registeredHandlers?.setTool) {
    registeredHandlers.setTool(tool);
  } else {
    useViewportStore.getState().setTool(tool);
  }
  return true;
}

function actionCancelTool(): boolean {
  if (registeredHandlers?.cancelTool) {
    const cancelled = registeredHandlers.cancelTool();
    if (cancelled) return true;
  }
  // Fall back to leaving measure/section mode at the store level.
  const store = useViewportStore.getState();
  if (store.tool !== "select") {
    store.setTool("select");
    return true;
  }
  return false;
}

function actionClearSelection(): boolean {
  if (!registeredHandlers?.clearSelection) return false;
  registeredHandlers.clearSelection();
  return true;
}

/* ==========================================================================
 * The table
 * ========================================================================== */

function descriptor(
  id: ViewportCommandId,
  title: string,
  keywords: readonly string[],
  keys: readonly string[] | undefined,
  run: () => boolean
): ViewportCommandDescriptor {
  return { id, title, keywords, keys, run };
}

/** Every viewport command, keyed by id (G2 consumes this object). */
export const viewportCommands: Readonly<Record<ViewportCommandId, ViewportCommandDescriptor>> = {
  fit: descriptor("fit", VIEWPORT_COPY.fitLabel, ["zoom", "frame", "home"], ["F"], actionFit),
  "view.front": descriptor("view.front", STANDARD_VIEW_LABELS_ZH.front, ["front", "front view"], ["1"], () =>
    actionStandardView("front")
  ),
  "view.back": descriptor("view.back", STANDARD_VIEW_LABELS_ZH.back, ["back"], ["5"], () =>
    actionStandardView("back")
  ),
  "view.left": descriptor("view.left", STANDARD_VIEW_LABELS_ZH.left, ["left"], ["6"], () =>
    actionStandardView("left")
  ),
  "view.right": descriptor("view.right", STANDARD_VIEW_LABELS_ZH.right, ["right"], ["3"], () =>
    actionStandardView("right")
  ),
  "view.top": descriptor("view.top", STANDARD_VIEW_LABELS_ZH.top, ["top", "plan"], ["2"], () =>
    actionStandardView("top")
  ),
  "view.bottom": descriptor("view.bottom", STANDARD_VIEW_LABELS_ZH.bottom, ["bottom"], ["7"], () =>
    actionStandardView("bottom")
  ),
  "view.iso": descriptor("view.iso", STANDARD_VIEW_LABELS_ZH.iso, ["iso", "isometric"], ["4"], () =>
    actionStandardView("iso")
  ),
  "section.toggle": descriptor("section.toggle", "剖切开关（近似）", ["section", "cut", "clip"], ["X"], actionToggleSection),
  "section.flip": descriptor("section.flip", "翻转剖切方向", ["flip", "reverse"], ["Shift+X"], actionFlipSection),
  "section.axis.next": descriptor("section.axis.next", "切换剖切轴", ["axis", "x", "y", "z"], undefined, actionCycleSectionAxis),
  "display.next": descriptor("display.next", "切换显示样式", ["display", "style", "shading", "wireframe"], ["W"], actionNextDisplay),
  "display.shaded": descriptor("display.shaded", "着色", ["shaded"], undefined, () => actionSetDisplay("shaded")),
  "display.shaded-edges": descriptor("display.shaded-edges", "着色 + 边线", ["edges"], undefined, () =>
    actionSetDisplay("shaded-edges")
  ),
  "display.wireframe": descriptor("display.wireframe", "线框", ["wireframe"], undefined, () =>
    actionSetDisplay("wireframe")
  ),
  "display.transparent": descriptor("display.transparent", "半透明", ["transparent", "ghost"], undefined, () =>
    actionSetDisplay("transparent")
  ),
  "projection.toggle": descriptor("projection.toggle", "透视 / 正交切换", ["projection", "ortho", "perspective"], ["Shift+P"], actionToggleProjection),
  "viewcube.toggle": descriptor("viewcube.toggle", "显示/隐藏视图立方", ["viewcube", "cube"], ["V"], actionToggleViewCube),
  "grid.toggle": descriptor("grid.toggle", "显示/隐藏网格", ["grid", "ground"], ["G"], actionToggleGrid),
  "tool.select": descriptor("tool.select", "选择工具", ["select"], undefined, () => actionSetTool("select")),
  "tool.measure": descriptor("tool.measure", "测量工具（网格精度）", ["measure", "distance"], undefined, () =>
    actionSetTool("measure")
  ),
  "tool.section": descriptor("tool.section", "剖切工具（近似）", ["section"], undefined, () => actionSetTool("section")),
  "tool.cancel": descriptor("tool.cancel", "取消当前工具", ["escape", "cancel"], ["Esc"], actionCancelTool),
  "selection.clear": descriptor("selection.clear", VIEWPORT_COPY.clearSelection, ["clear", "deselect"], undefined, actionClearSelection),
};

/** All commands in table order (palette listing). */
export const VIEWPORT_COMMAND_LIST: readonly ViewportCommandDescriptor[] = Object.values(viewportCommands);

/** Run one command by id; returns false when nothing handled it. */
export function runViewportCommand(id: ViewportCommandId): boolean {
  return viewportCommands[id]?.run() ?? false;
}

/* ==========================================================================
 * Keyboard mapping
 * ========================================================================== */

/** The key fields the matcher reads (native KeyboardEvent satisfies it). */
export interface ViewportKeyEventLike {
  readonly key: string;
  readonly ctrlKey?: boolean;
  readonly metaKey?: boolean;
  readonly altKey?: boolean;
  readonly shiftKey?: boolean;
}

/**
 * Map a keydown to a viewport command.
 *
 * Conflict resolution (03 report §2.3 + plan §5.1):
 *  - single-letter keys are viewport-local (only fire while the viewport has
 *    focus), so they cannot hijack text inputs;
 *  - any Ctrl/Meta/Alt combination is left to the global shortcut layer (G2),
 *    which is the only owner of OS-level chords;
 *  - `1..7` follow the standard-view order, `W` cycles display, `X` sections,
 *    `V` toggles the ViewCube, `G` the grid, `⇧P` the projection, `Esc` cancels.
 */
export function matchViewportKey(event: ViewportKeyEventLike): ViewportCommandId | null {
  if (event.ctrlKey || event.metaKey || event.altKey) return null;
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  switch (key) {
    case "f":
      return "fit";
    case "1":
      return "view.front";
    // 03 §2.3 order (same as the G2 command layer):
    // 1 front, 2 top, 3 right, 4 iso, 5 back, 6 left, 7 bottom.
    case "2":
      return "view.top";
    case "3":
      return "view.right";
    case "4":
      return "view.iso";
    case "5":
      return "view.back";
    case "6":
      return "view.left";
    case "7":
      return "view.bottom";
    case "x":
      return event.shiftKey ? "section.flip" : "section.toggle";
    case "w":
      return "display.next";
    case "v":
      return "viewcube.toggle";
    case "g":
      return "grid.toggle";
    // Plain `P` belongs to G2's pattern command; projection is `⇧P` (03 §2.3).
    case "p":
      return event.shiftKey ? "projection.toggle" : null;
    case "Escape":
      return "tool.cancel";
    default:
      return null;
  }
}

/* ==========================================================================
 * Context menu
 * ========================================================================== */

/**
 * The right-click menu as data (G2 may render it with its own Menu primitive;
 * WP-G3 also ships a minimal self-drawn menu that consumes this table).
 */
export function contextMenuItems(
  context: ViewportContextMenuContext
): ViewportContextMenuItem[] {
  const items: ViewportContextMenuItem[] = [
    { id: "header.view", label: "视图", kind: "header" },
    {
      ...menuItem("fit", VIEWPORT_COPY.fitLabel, "F", actionFit),
    },
    ...(["front", "back", "left", "right", "top", "bottom", "iso"] as const).map((view) =>
      menuItem(`view.${view}`, STANDARD_VIEW_LABELS_ZH[view], undefined, () =>
        actionStandardView(view)
      )
    ),
    { id: "separator.display", label: "", kind: "separator" },
    { id: "header.display", label: "显示样式", kind: "header" },
    ...DISPLAY_STYLES.map((style) =>
      menuItem(
        `display.${style}`,
        styleLabelZh(style),
        undefined,
        () => actionSetDisplay(style),
        context.displayStyle === style
      )
    ),
    { id: "separator.section", label: "", kind: "separator" },
    {
      ...menuItem(
        "section.toggle",
        VIEWPORT_COPY.sectionDisclaimer,
        "X",
        actionToggleSection,
        context.sectionEnabled
      ),
    },
    { ...menuItem("projection.toggle", "正交 / 透视切换", "⇧P", actionToggleProjection) },
    { id: "separator.selection", label: "", kind: "separator" },
    {
      ...menuItem("selection.clear", VIEWPORT_COPY.clearSelection, undefined, actionClearSelection),
      disabled: context.selectedFaceCount + context.selectedEdgeCount === 0,
      disabledReason:
        context.selectedFaceCount + context.selectedEdgeCount === 0 ? "当前没有选择" : undefined,
    },
  ];
  return items;
}

function menuItem(
  id: string,
  label: string,
  shortcut: string | undefined,
  action: () => void,
  checked?: boolean
): ViewportContextMenuItem {
  return { id, label, shortcut, action, checked, kind: "item" };
}

function styleLabelZh(style: DisplayStyle): string {
  switch (style) {
    case "shaded":
      return "着色";
    case "shaded-edges":
      return "着色 + 边线";
    case "wireframe":
      return "线框（非斑马）";
    case "transparent":
      return "半透明";
  }
}

/** Display-style descriptor lookup used by the HUD (re-exported convenience). */
export function displayStyleAfter(current: DisplayStyle): DisplayStyle {
  return nextDisplayStyle(current);
}
