/**
 * AETHER-CAD · ToolRegistry (WP-G3)
 * ============================================================================
 * The viewport has exactly three tools — `select`, `measure`, `section` — and
 * one of them is active at any time. Keeping the tool set small is deliberate:
 * every mode must be honest (no fake "sketch"/"zebra" modes) and every mode
 * must have a cursor, a one-line hint and an Esc exit.
 *
 * The registry is a plain observable value object: React subscribes to the
 * store, the engine reads the current tool on pointer events, and `Esc` calls
 * `cancel()` (falls back to `select`).
 * ============================================================================
 */

import type { ViewportTool } from "../types";

/** Static definition of one tool. */
export interface ToolDefinition {
  readonly id: ViewportTool;
  readonly labelZh: string;
  readonly labelEn: string;
  /** CSS cursor while the tool is active. */
  readonly cursor: string;
  /** One-line hint shown in the HUD (includes the Esc escape hatch). */
  readonly hintZh: string;
}

/** Tool table — single source for HUD hints + cursors. */
export const TOOL_DEFINITIONS: Readonly<Record<ViewportTool, ToolDefinition>> = {
  select: {
    id: "select",
    labelZh: "选择",
    labelEn: "Select",
    cursor: "default",
    hintZh: "选择：点击面/边；Shift+拖=平移，中键=平移，滚轮=光标锚定缩放，F=适配。",
  },
  measure: {
    id: "measure",
    labelZh: "测量",
    labelEn: "Measure",
    cursor: "crosshair",
    hintZh: "测量：点选 2 点=距离，第 3 点=角度（第 2 点为顶点）；Esc 结束（网格精度）。",
  },
  section: {
    id: "section",
    labelZh: "剖切",
    labelEn: "Section",
    cursor: "row-resize",
    hintZh: "剖切（近似）：上下拖动调整裁剪深度；X 开关，Esc 退出工具。",
  },
} as const;

/** All tools in toolbar order. */
export const VIEWPORT_TOOLS: readonly ViewportTool[] = ["select", "measure", "section"] as const;

/** Observable current tool. */
export class ToolRegistry {
  private tool: ViewportTool = "select";
  private readonly listeners = new Set<(tool: ViewportTool) => void>();

  /** The active tool. */
  get current(): ViewportTool {
    return this.tool;
  }

  /** Activate a tool (no-op when already active). */
  setTool(tool: ViewportTool): void {
    if (tool === this.tool) return;
    this.tool = tool;
    for (const listener of this.listeners) listener(this.tool);
  }

  /**
   * Cancel the current mode: tools return to `select`.
   * Returns true when something was cancelled (Esc handler semantics).
   */
  cancel(): boolean {
    if (this.tool === "select") return false;
    this.setTool("select");
    return true;
  }

  /** Current cursor token for the canvas element. */
  getCursor(): string {
    return TOOL_DEFINITIONS[this.tool].cursor;
  }

  /** Current HUD hint. */
  getHint(): string {
    return TOOL_DEFINITIONS[this.tool].hintZh;
  }

  /** Current tool definition. */
  getDefinition(): ToolDefinition {
    return TOOL_DEFINITIONS[this.tool];
  }

  /** Subscribe to tool changes; returns an unsubscribe function. */
  subscribe(listener: (tool: ViewportTool) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  /** Remove every listener (engine dispose). */
  dispose(): void {
    this.listeners.clear();
  }
}
