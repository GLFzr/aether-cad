/**
 * AETHER-CAD · Viewport domain types (WP-G3)
 * ============================================================================
 * Shared vocabulary between the pure engine (`features/viewport/engine/*`), the
 * React chrome (`Viewport3D` / `ViewportHUD` / `ViewCube`) and
 * `store/viewportStore.ts`.
 *
 * Rules
 *  - Type-only + frozen constant tables here: no React, no three.js objects.
 *  - Honest naming is part of the contract: `"wireframe"` is **线框**, never
 *    "Zebra"; the section feature is **可视裁剪（近似）**, never "cut geometry"
 *    (capability matrix H2/H4; plan §7 G-7).
 * ============================================================================
 */

import type {
  StandardView,
  Vec3Tuple,
} from "../../lib/viewportMath";

export type { StandardView, Vec3Tuple };
export { STANDARD_VIEWS, STANDARD_VIEW_DIRECTIONS } from "../../lib/viewportMath";

/* ==========================================================================
 * Display styles (Fusion's four engineering modes)
 * ========================================================================== */

/**
 * Display styles. Four modes, deliberately the Fusion set (plan §5 G3):
 * `shaded | shaded-edges | wireframe | transparent`.
 *
 * Note: the legacy "Class-A Zebra" toggle was only `wireframe + shiny material`
 * — it is renamed to 线框 and MUST NOT be presented as a curvature/zebra check
 * (capability matrix H2).
 */
export type DisplayStyle = "shaded" | "shaded-edges" | "wireframe" | "transparent";

/** Display styles in cycle order (`W` walks this list). */
export const DISPLAY_STYLES: readonly DisplayStyle[] = [
  "shaded",
  "shaded-edges",
  "wireframe",
  "transparent",
] as const;

/** One display-style descriptor with its honest label + caveat. */
export interface DisplayStyleDescriptor {
  readonly id: DisplayStyle;
  readonly labelZh: string;
  readonly labelEn: string;
  readonly shortZh: string;
  /** Surfaced as a tooltip; required when the name could over-promise. */
  readonly honestyNote?: string;
}

/** Display style table (single source for HUD labels + tooltips). */
export const DISPLAY_STYLE_DESCRIPTORS: Readonly<Record<DisplayStyle, DisplayStyleDescriptor>> = {
  shaded: {
    id: "shaded",
    labelZh: "着色",
    labelEn: "Shaded",
    shortZh: "着色",
  },
  "shaded-edges": {
    id: "shaded-edges",
    labelZh: "着色 + 边线",
    labelEn: "Shaded with edges",
    shortZh: "边线",
  },
  wireframe: {
    id: "wireframe",
    labelZh: "线框",
    labelEn: "Wireframe",
    shortZh: "线框",
    honestyNote:
      "线框显示（原 Class-A Zebra 已更名）。当前不提供曲率/斑马反射渲染，请勿作为曲面质量检查依据 (H2)。",
  },
  transparent: {
    id: "transparent",
    labelZh: "半透明",
    labelEn: "Transparent",
    shortZh: "透明",
    honestyNote: "半透明仅改变渲染透明度，不表示任何几何/质量状态。",
  },
} as const;

/* ==========================================================================
 * Projection / view label
 * ========================================================================== */

/** Projection mode. */
export type ViewportProjection = "perspective" | "orthographic";

/** Display labels for the two projections. */
export const PROJECTION_LABELS: Readonly<Record<ViewportProjection, string>> = {
  perspective: "透视",
  orthographic: "正交",
};

/** View label shown top-left. `custom` after free orbit; corner views are 8. */
export type CornerView =
  | "front-left-top"
  | "front-right-top"
  | "back-left-top"
  | "back-right-top"
  | "front-left-bottom"
  | "front-right-bottom"
  | "back-left-bottom"
  | "back-right-bottom";

/** All eight ViewCube corner views. */
export const CORNER_VIEWS: readonly CornerView[] = [
  "front-right-top",
  "front-left-top",
  "back-right-top",
  "back-left-top",
  "front-right-bottom",
  "front-left-bottom",
  "back-right-bottom",
  "back-left-bottom",
] as const;

/** Direction (target → camera) for each corner view. */
export const CORNER_VIEW_DIRECTIONS: Readonly<Record<CornerView, Vec3Tuple>> = {
  "front-right-top": [1, -1, 1],
  "front-left-top": [-1, -1, 1],
  "back-right-top": [1, 1, 1],
  "back-left-top": [-1, 1, 1],
  "front-right-bottom": [1, -1, -1],
  "front-left-bottom": [-1, -1, -1],
  "back-right-bottom": [1, 1, -1],
  "back-left-bottom": [-1, 1, -1],
} as const;

/** Human labels for standard views (zh). */
export const STANDARD_VIEW_LABELS_ZH: Readonly<Record<StandardView, string>> = {
  front: "前视",
  back: "后视",
  left: "左视",
  right: "右视",
  top: "顶视",
  bottom: "底视",
  iso: "等轴测",
};

/** Human labels for standard views (en). */
export const STANDARD_VIEW_LABELS_EN: Readonly<Record<StandardView, string>> = {
  front: "Front",
  back: "Back",
  left: "Left",
  right: "Right",
  top: "Top",
  bottom: "Bottom",
  iso: "Isometric",
};

/** What the top-left view chip shows. */
export type ViewLabel = StandardView | "custom";

/* ==========================================================================
 * Tools / selection
 * ========================================================================== */

/** Active viewport tool. */
export type ViewportTool = "select" | "measure" | "section";

/** Selection filter (what a click may pick). */
export type SelectionFilter = "all" | "face" | "edge";

/** Labels for the selection filter. */
export const SELECTION_FILTER_LABELS: Readonly<Record<SelectionFilter, string>> = {
  all: "全部",
  face: "面",
  edge: "边",
};

/* ==========================================================================
 * Section / clipping
 * ========================================================================== */

/** Section axis. */
export type SectionAxis = "x" | "y" | "z";

/** All section axes (UI order). */
export const SECTION_AXES: readonly SectionAxis[] = ["z", "x", "y"] as const;

/** Section state (the `sectionCutZ` legacy flag is mirrored into `value`). */
export interface SectionState {
  readonly enabled: boolean;
  readonly axis: SectionAxis;
  readonly value: number;
  readonly flipped: boolean;
}

/** Default section state: off, Z axis, mid-model depth. */
export const DEFAULT_SECTION: SectionState = {
  enabled: false,
  axis: "z",
  value: 50,
  flipped: false,
} as const;

/* ==========================================================================
 * Selection / stats / measurements
 * ========================================================================== */

/** Aggregate of what is currently selected (Inspector / status bar consume it). */
export interface ViewportSelectionStats {
  readonly faces: number;
  readonly edges: number;
}

/** Per-frame engine stats sampled into the store at a low rate. */
export interface ViewportStats {
  /** Triangles drawn by the last rendered frame. */
  readonly triangles: number;
  /** Milliseconds spent inside the last frame (listeners + render). */
  readonly frameMs: number;
  /** Draw calls reported by the renderer. */
  readonly calls: number;
  /** Frames rendered since mount (0 in a headless/jsdom environment). */
  readonly frames: number;
  /** False when WebGL could not be created (jsdom, blocked GPU). */
  readonly rendered: boolean;
}

/** A rendered measurement annotation. */
export interface ViewportMeasurement {
  readonly id: string;
  readonly kind: "distance" | "angle";
  /** Two points for distance; three (a, vertex, c) for angle. */
  readonly points: readonly Vec3Tuple[];
  readonly label: string;
  readonly valueMm?: number;
  readonly valueDeg?: number;
}

/* ==========================================================================
 * Command ids (the exported command table G2 will consume)
 * ========================================================================== */

/** One-shot viewport commands. */
export type ViewportCommandId =
  | "fit"
  | "view.front"
  | "view.back"
  | "view.left"
  | "view.right"
  | "view.top"
  | "view.bottom"
  | "view.iso"
  | "section.toggle"
  | "section.flip"
  | "section.axis.next"
  | "display.next"
  | "display.shaded"
  | "display.shaded-edges"
  | "display.wireframe"
  | "display.transparent"
  | "projection.toggle"
  | "viewcube.toggle"
  | "grid.toggle"
  | "tool.select"
  | "tool.measure"
  | "tool.section"
  | "tool.cancel"
  | "selection.clear";

/** One command descriptor exported for the G2 registry / palettes. */
export interface ViewportCommandDescriptor {
  readonly id: ViewportCommandId;
  /** Human title (zh-CN default; the registry localises later). */
  readonly title: string;
  /** Extra search keywords (English alias / DSL verbs). */
  readonly keywords: readonly string[];
  /** Display keys (normalized for the app shortcut layer). */
  readonly keys?: readonly string[];
  readonly run: () => boolean;
}

/* ==========================================================================
 * Context menu
 * ========================================================================== */

/** One context-menu entry; `action` absent means the entry is disabled. */
export interface ViewportContextMenuItem {
  readonly id: string;
  readonly label: string;
  readonly shortcut?: string;
  readonly disabled?: boolean;
  readonly disabledReason?: string;
  readonly checked?: boolean;
  /** "separator" draws a hairline instead of a row. */
  readonly kind?: "item" | "separator" | "header";
  readonly action?: () => void;
}

/** What the viewport knows when the context menu opens. */
export interface ViewportContextMenuContext {
  readonly selectedFaceCount: number;
  readonly selectedEdgeCount: number;
  readonly displayStyle: DisplayStyle;
  readonly projection: ViewportProjection;
  readonly sectionEnabled: boolean;
  readonly tool: ViewportTool;
}

/* ==========================================================================
 * Honest copy (single source; i18n migration is G2/G5's job — see REPORT §6)
 * ========================================================================== */

/** All user-facing viewport strings. Bilingual glosses where disclosing risk. */
export const VIEWPORT_COPY = {
  emptyTitle: "暂无几何",
  emptyDescription: "运行一次求值或打开模型后，网格会出现在这里。",
  noMeshTitle: "该步未包含网格",
  noMeshDescription:
    "内核在本次求值中省略了网格（mesh_included=false）。这是降级结果，不是空模型；可重试或检查内核日志 (H14)。",
  loadingMesh: "正在加载网格…",
  fallbackTitle: "二进制网格不可用 — 当前为 JSON 兜底",
  binaryEndpointNote: "网格走二进制端点；当前为 JSON 兜底。",
  mockMeshNote: "离线 Mock 场景：网格来自本地 JSON，无内核二进制端点。",
  retry: "重试",
  webglUnavailableTitle: "WebGL 不可用 — 视口已降级",
  webglUnavailableDescription:
    "当前环境无法创建 WebGL 上下文（例如 jsdom / 禁用 GPU）。引擎与 HUD 仍已挂载，几何与相机状态可继续使用。",
  sectionDisclaimer: "可视裁剪（近似）",
  sectionDisclaimerDetail: "客户端裁剪平面，非精确剖面几何（H4）。",
  zebraMappedNote: "旧「Class-A Zebra」开关已映射为「线框」；不提供曲率/斑马渲染（H2）。",
  sketchExperimental: "顶视（实验性：仅相机对齐，非草图模式）(H3)。",
  anchorsReadOnly: "锚点标记仅表示已记录的语义选区 (H17)。",
  measureHint: "测量：点选 2 点=距离，第 3 点=角度（第 2 点为顶点）；Esc 结束。",
  selectHint: "选择：点击面/边；Shift+拖=平移，中键=平移，滚轮=光标锚定缩放。",
  sectionHint: "剖切：上下拖动调整裁剪深度；X 开关，Esc 退出工具。",
  measurePrecision: "网格精度",
  fitLabel: "适配视图",
  clearSelection: "清除选择",
  viewCubeShow: "显示视图立方",
  viewCubeHide: "隐藏视图立方",
  triadLabel: "坐标轴",
  statsLabel: "性能",
  warningsLabel: "视口提示",
  closeMenu: "关闭",
  contextMenuLabel: "视口菜单",
} as const;
