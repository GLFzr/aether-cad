/**
 * AETHER-CAD · design-token contract tests (WP-G0 PATCH-R1)
 * ---------------------------------------------------------------------------
 * Offline guard rails for the two token→utility gaps found by the WP-G0 review:
 *
 *  - P1-1: `text-num` / `text-body-em` were used by components but never
 *    defined, so Tailwind silently dropped the utilities. Both must exist as
 *    CSS variables (checked by `tools/ui_gate/check_ui_tokens.py`), as Tailwind
 *    `fontSize` aliases (checked here) and in the TS token mirror (here).
 *  - P1-2: `bg-selection/20` / `even:bg-fill/40` were silently dropped because
 *    `selection` / `fill` are complete colours. The fix adds pre-blended
 *    `--selection-tint` / `--fill-zebra` tokens; this file keeps the aliases,
 *    the TS mirror and the Table usage in sync.
 *
 * CSS *text* rules (tokens / base material degrade) and the "the built CSS
 * really contains these utilities" assertion live in
 * `tools/ui_gate/check_ui_tokens.py`: vitest stubs `.css` imports (so their
 * source text is not importable here) and the built-CSS check needs a real
 * Tailwind compile, which the gate script performs offline.
 */
import { describe, expect, it } from "vitest";

import { cssVars, fontSize, palette } from "../design/tokens";
import tableSource from "../components/primitives/Table.tsx?raw";
import tailwindConfigSource from "../../tailwind.config.js?raw";

describe("type scale aliases (P1-1)", () => {
  it("aliases text-num to the 12/16 numeric step", () => {
    expect(tailwindConfigSource).toMatch(/num:\s*\[\s*"var\(--text-num-size\)"/);
    expect(tailwindConfigSource).toMatch(/lineHeight:\s*"var\(--text-num-line\)"/);
    expect(tailwindConfigSource).toMatch(/letterSpacing:\s*"var\(--text-num-tracking\)"/);
  });

  it("aliases text-body-em to the 13/16 weight-500 step", () => {
    expect(tailwindConfigSource).toMatch(/"body-em":\s*\[\s*"var\(--text-body-em-size\)"/);
    expect(tailwindConfigSource).toMatch(
      /"body-em":\s*\[[\s\S]*?fontWeight:\s*"500"[\s\S]*?\],/
    );
  });

  it("mirrors both steps in the TS token table (same numbers as 02 §3.2.2)", () => {
    expect(fontSize.num).toEqual({ size: 12, lineHeight: 16, letterSpacing: 0, weight: 400 });
    expect(fontSize.bodyEm).toEqual({
      size: 13,
      lineHeight: 16,
      letterSpacing: -0.08,
      weight: 500,
    });
  });
});

describe("pre-blended row tints (P1-2)", () => {
  it("aliases the tint tokens in the Tailwind colour theme", () => {
    expect(tailwindConfigSource).toMatch(/tint:\s*"var\(--selection-tint\)"/);
    expect(tailwindConfigSource).toMatch(/zebra:\s*"var\(--fill-zebra\)"/);
  });

  it("mirrors the tint tokens for both themes", () => {
    expect(palette.light.semantic.selectionTint).toBe("rgba(0, 136, 255, 0.20)");
    expect(palette.dark.semantic.selectionTint).toBe("rgba(0, 145, 255, 0.20)");
    expect(palette.light.semantic.fillZebra).toBe("rgba(0, 0, 0, 0.024)");
    expect(palette.dark.semantic.fillZebra).toBe("rgba(255, 255, 255, 0.04)");
    expect(cssVars.selectionTint).toBe("--selection-tint");
    expect(cssVars.fillZebra).toBe("--fill-zebra");
  });

  it("uses only the pre-blended tokens for table row backgrounds", () => {
    expect(tableSource).toContain("bg-selection-tint");
    expect(tableSource).toContain("even:bg-fill-zebra");
    // Alpha modifiers on the complete-colour groups never generate CSS.
    // Strip comment lines first: the file header *documents* the bad pattern.
    const codeOnly = tableSource
      .split("\n")
      .filter((line) => !/^\s*(\/\/|\*|\/\*)/.test(line))
      .join("\n");
    expect(codeOnly).not.toMatch(/[:\s"']bg-(?:fill|selection)\//);
  });
});

describe("opaque material fallbacks (P1-6)", () => {
  it("mirrors the solid fallbacks for both themes", () => {
    expect(palette.light.semantic.matSolidThin).toBe("#FCFCFD");
    expect(palette.light.semantic.matSolidPopover).toBe("#FFFFFF");
    expect(palette.dark.semantic.matSolidThin).toBe("#242426");
    expect(palette.dark.semantic.matSolidPopover).toBe("#2C2C2E");
    expect(cssVars.matSolidThin).toBe("--mat-solid-thin");
    expect(cssVars.matSolidRegular).toBe("--mat-solid-regular");
    expect(cssVars.matSolidThick).toBe("--mat-solid-thick");
    expect(cssVars.matSolidPopover).toBe("--mat-solid-popover");
  });
});
