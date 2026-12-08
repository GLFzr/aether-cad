/**
 * WP-G2 · Cross-WP host-contract compatibility (type-level + behavioural)
 * ============================================================================
 * The shell (G1) and the viewport (G3) wire themselves into the command layer by
 * calling `setCommandHost(...)`. That only works if their structurally-declared
 * adapters are assignable to the frozen G2 interfaces — this file makes the
 * compatibility a compile-time fact and proves the behavioural half.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ViewportHostApi } from "../features/viewport/hostAdapter";
import { CATALOG_COMMANDS } from "./catalog";
import { setCommandHost, type ViewportCommandApi } from "./host";
import { commandRegistry } from "./registry";

/**
 * Compile-time assertion: WP-G3's `createViewportHostApi()` result must satisfy
 * the G2 `ViewportCommandApi`. If either side drifts, `tsc` fails here instead
 * of at Lead-integration time.
 */
const g3ViewportHostIsCompatible: ViewportHostApi extends Partial<ViewportCommandApi>
  ? true
  : false = true;

beforeEach(() => {
  setCommandHost(null);
  commandRegistry.reset(CATALOG_COMMANDS);
});

describe("G3 viewport host adapter", () => {
  it("is structurally assignable to the G2 ViewportCommandApi", () => {
    expect(g3ViewportHostIsCompatible).toBe(true);
  });

  it("flips pending viewport commands live with a G3-shaped host object", () => {
    const calls: string[] = [];
    const host: ViewportHostApi = {
      fit: () => calls.push("fit"),
      resetView: () => calls.push("reset"),
      setStandardView: (view) => calls.push(`view:${view}`),
      setDisplayStyle: (style) => calls.push(`style:${style}`),
      setSection: (enabled) => calls.push(`section:${String(enabled)}`),
      toggleSection: () => calls.push("section:toggle"),
      flipSection: () => calls.push("section:flip"),
      setViewCubeVisible: (visible) => calls.push(`cube:${String(visible)}`),
      zoomIn: () => calls.push("zoom:in"),
      zoomOut: () => calls.push("zoom:out"),
      startMeasure: () => calls.push("measure"),
      getState: () => ({ displayStyle: "edges", sectionEnabled: false, viewCubeVisible: true }),
    };
    setCommandHost({ viewport: host });

    expect(commandRegistry.resolveState("view.fit").kind).toBe("live");
    expect(commandRegistry.resolveState("view.section.on").kind).toBe("live");
    expect(commandRegistry.resolveState("inspect.measure").kind).toBe("live");
    // Still honest: G6-ish commands remain pending even with a viewport host.
    expect(commandRegistry.resolveState("inspect.dfm").kind).toBe("pending");
  });

  it("executes a standard view through the host exactly once", async () => {
    const setStandardView = vi.fn();
    setCommandHost({
      viewport: {
        setStandardView,
        fit: vi.fn(),
        resetView: vi.fn(),
        setDisplayStyle: vi.fn(),
        toggleSection: vi.fn(),
        flipSection: vi.fn(),
        setViewCubeVisible: vi.fn(),
      },
    });
    const result = await commandRegistry.dispatch("view.iso");
    expect(result.outcome).toBe("executed");
    expect(setStandardView).toHaveBeenCalledWith("iso");
  });
});
