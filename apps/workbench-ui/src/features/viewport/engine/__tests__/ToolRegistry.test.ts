/** ToolRegistry tests: the three honest tools, cursors, Esc and subscriptions. */

import { describe, expect, it, vi } from "vitest";
import { TOOL_DEFINITIONS, ToolRegistry, VIEWPORT_TOOLS } from "../ToolRegistry";

describe("ToolRegistry", () => {
  it("starts in select mode with the default cursor", () => {
    const registry = new ToolRegistry();
    expect(registry.current).toBe("select");
    expect(registry.getCursor()).toBe("default");
    expect(registry.getHint()).toContain("选择");
  });

  it("activates measure/section with their own cursor and hint", () => {
    const registry = new ToolRegistry();
    registry.setTool("measure");
    expect(registry.getCursor()).toBe("crosshair");
    expect(registry.getHint()).toContain("测量");
    expect(registry.getHint()).toContain("网格精度");

    registry.setTool("section");
    expect(registry.getCursor()).toBe("row-resize");
    expect(registry.getHint()).toContain("剖切");
  });

  it("cancels back to select exactly once (Esc semantics)", () => {
    const registry = new ToolRegistry();
    registry.setTool("measure");
    expect(registry.cancel()).toBe(true);
    expect(registry.current).toBe("select");
    expect(registry.cancel()).toBe(false);
  });

  it("notifies subscribers only on real changes", () => {
    const registry = new ToolRegistry();
    const listener = vi.fn();
    const unsubscribe = registry.subscribe(listener);
    registry.setTool("select");
    expect(listener).not.toHaveBeenCalled();
    registry.setTool("section");
    expect(listener).toHaveBeenCalledWith("section");
    unsubscribe();
    registry.setTool("measure");
    expect(listener).toHaveBeenCalledTimes(1);
    registry.dispose();
  });

  it("exposes exactly three honest tools (no fake sketch/zebra mode)", () => {
    expect(VIEWPORT_TOOLS).toEqual(["select", "measure", "section"]);
    for (const tool of VIEWPORT_TOOLS) {
      expect(TOOL_DEFINITIONS[tool].hintZh.length).toBeGreaterThan(0);
      expect(TOOL_DEFINITIONS[tool].cursor.length).toBeGreaterThan(0);
    }
  });
});
