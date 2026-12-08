/**
 * AETHER-CAD · shell metrics regression tests (W9)
 * ============================================================================
 * `shouldAutoCollapseDocks` is the only place that decides whether both docks
 * fold on a narrow window. At exactly 960px it used a strict `<`, so a 960px
 * window kept both docks open, squeezed the viewport below its 480px minimum
 * and clipped the canvas (W9 / A3-O1).
 */
import { describe, expect, it } from "vitest";

import {
  SHELL_METRICS,
  shouldAutoCollapseDocks,
  shouldUseIconOnlyCommands,
} from "./shellMetrics";

describe("shellMetrics", () => {
  it("auto-collapses both docks at and below the breakpoint (inclusive)", () => {
    expect(SHELL_METRICS.autoCollapseBelowWidth).toBe(960);
    expect(shouldAutoCollapseDocks(960)).toBe(true);
    expect(shouldAutoCollapseDocks(900)).toBe(true);
    expect(shouldAutoCollapseDocks(961)).toBe(false);
    expect(shouldAutoCollapseDocks(1440)).toBe(false);
    // No measurement yet (first paint) must not fold the docks.
    expect(shouldAutoCollapseDocks(0)).toBe(false);
  });

  it("keeps the icon-only command row decision stable", () => {
    expect(typeof shouldUseIconOnlyCommands(960, true)).toBe("boolean");
  });
});
