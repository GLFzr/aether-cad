/**
 * WP-G2 · DSL table + insertion planner tests
 * ---------------------------------------------------------------------------
 * The red line: never insert an operator the kernel does not have, never insert
 * into a pipeline without an upstream solid, and use the real parameter names.
 */
import { describe, expect, it } from "vitest";

import {
  DSL_OPERATORS,
  DSL_REFUSED_OPERATORS,
  appendStatement,
  findLastHandleName,
  findUnbalancedBracket,
  isKnownOperator,
  lookupOperator,
  planOperatorInsert,
  planRawStatement,
  suggestOperator,
  uniqueHandleName,
} from "./dsl";

const REPORT_NAMES = [
  "box",
  "extrude",
  "revolve",
  "sweep",
  "cylinder",
  "sphere",
  "cone",
  "torus",
  "nurbs_patch",
  "nurbs_surface",
  "gear",
  "helix",
  "thread",
  "boolean_union",
  "boolean_intersect",
  "boolean_subtract",
  "drill_hole",
  "counterbore",
  "pattern_circular",
  "linear_pattern",
  "mirror",
  "translate",
  "rotate",
  "scale",
  "rib",
  "fillet",
  "chamfer",
  "shell",
  "loft_g3",
] as const;

describe("DSL operator table", () => {
  it("contains exactly the 29 real operators from 05 §3.3", () => {
    expect(DSL_OPERATORS).toHaveLength(REPORT_NAMES.length);
    const names = new Set(DSL_OPERATORS.map((operator) => operator.name));
    for (const name of REPORT_NAMES) expect(names.has(name), `${name} missing`).toBe(true);
    // The UI brief writes `hole(` but the kernel operator is `drill_hole`.
    expect(isKnownOperator("hole")).toBe(false);
    expect(isKnownOperator("drill_hole")).toBe(true);
    expect(lookupOperator("hole_wizard")?.name).toBe("drill_hole");
  });

  it("lists the four explicit refusals from 05 §3.8 with documented alternatives", () => {
    expect(DSL_REFUSED_OPERATORS.map((entry) => entry.name).sort()).toEqual([
      "export_stp",
      "route_tube_ybc",
      "sheetmetal_flange",
      "unfold_dxf",
    ]);
    for (const refused of DSL_REFUSED_OPERATORS) {
      expect(refused.reasonKey.startsWith("cmd.refused.")).toBe(true);
      expect(refused.alternative.length).toBeGreaterThan(0);
    }
  });
});

describe("insertion planner", () => {
  it("inserts a standalone primitive statement on an empty source", () => {
    const plan = planOperatorInsert("", "box");
    expect(plan.ok).toBe(true);
    if (!plan.ok) return;
    expect(plan.handle).toBe("box_1");
    expect(plan.statement).toBe("let box_1 = box(dx = 100mm, dy = 80mm, dz = 50mm);");
    expect(plan.source).toBe(`${plan.statement}\n`);
  });

  it("appends a feature step to the last pipeline (a named solid is NOT a pipeline head)", () => {
    const source = "let body = box(dx = 100mm, dy = 80mm, dz = 50mm);\n";
    const plan = planOperatorInsert(source, "fillet");
    expect(plan.ok).toBe(true);
    if (!plan.ok) return;
    expect(plan.handle).toBe("body");
    expect(plan.statement).toBe(
      "|> fillet(target = edges(convex && axis_max(+Z)), radius = 2mm);"
    );
    expect(plan.source).toBe(
      "let body = box(dx = 100mm, dy = 80mm, dz = 50mm)\n" +
        "    |> fillet(target = edges(convex && axis_max(+Z)), radius = 2mm);\n"
    );
    // Regression (W9 / A3-D1): `let b = body |> op(…)` is not AetherScript — the
    // kernel parses `body` as a zero-arg operation and answers HTTP 422.
    expect(plan.source).not.toMatch(/let\s+\w+\s*=\s*\w+\s*\|>/);
    expect(plan.noteKey).toBeUndefined();
  });

  it("appends to the LAST pipeline of a multi-body source, keeping earlier bodies intact", () => {
    const source =
      "let a = box(dx = 10mm, dy = 10mm, dz = 10mm);\n" +
      "let b = cylinder(radius = 4mm, height = 10mm)\n" +
      "    |> drill_hole(center = [4mm, 4mm, 0mm], diameter = 2mm, depth = 10mm);\n";
    const plan = planOperatorInsert(source, "shell");
    expect(plan.ok).toBe(true);
    if (!plan.ok) return;
    expect(plan.handle).toBe("b");
    expect(plan.source.startsWith("let a = box(dx = 10mm, dy = 10mm, dz = 10mm);\n")).toBe(true);
    expect(plan.source.endsWith("depth = 10mm)\n    |> shell(open_faces = faces(normal ~ +Z), thickness = 2mm);\n")).toBe(true);
  });

  it("refuses a feature operator with no upstream solid", () => {
    const plan = planOperatorInsert("", "fillet");
    expect(plan.ok).toBe(false);
    if (plan.ok) return;
    expect(plan.code).toBe("no-upstream");
    expect(plan.reasonKey).toBe("cmd.line.noUpstream");
  });

  it("refuses explicitly rejected operators and suggests the real name", () => {
    const refused = planOperatorInsert("let body = box();", "sheetmetal_flange");
    expect(refused.ok).toBe(false);
    if (!refused.ok) {
      expect(refused.code).toBe("refused");
      expect(refused.reasonKey).toBe("cmd.refused.sheetmetalFlange");
    }

    const unknown = planOperatorInsert("", "hole");
    expect(unknown.ok).toBe(false);
    if (!unknown.ok) {
      expect(unknown.code).toBe("unknown");
      expect(unknown.suggestion).toBe("drill_hole");
    }
  });

  it("uses the real nurbs_patch arguments (points/nu/nv, not a control_net shorthand)", () => {
    const plan = planOperatorInsert("", "nurbs_patch");
    expect(plan.ok).toBe(true);
    if (!plan.ok) return;
    expect(plan.statement).toContain("points = [[0mm, 0mm, 0mm]");
    // A degree-2 patch needs 3 poles per direction, so the default net must be
    // 3x3 (W9 / A3: the old 2x2 defaults were rejected by the kernel).
    expect(plan.statement).toContain("nu = 3");
    expect(plan.statement).toContain("nv = 3");
    expect(plan.statement).not.toContain("control_net");
    expect(plan.noteKey).toBe("cmd.note.nurbs");
  });

  it("appends a free-form DSL call to the last pipeline exactly as typed", () => {
    const source =
      "let body = box(dx = 10mm, dy = 10mm, dz = 10mm)\n" +
      "    |> fillet(radius = 1mm);\n";
    const plan = planRawStatement(source, "chamfer(distance = 2mm)");
    expect(plan.ok).toBe(true);
    if (!plan.ok) return;
    expect(plan.handle).toBe("body");
    expect(plan.statement).toBe("|> chamfer(distance = 2mm);");
    expect(plan.source).toBe(
      "let body = box(dx = 10mm, dy = 10mm, dz = 10mm)\n" +
        "    |> fillet(radius = 1mm)\n" +
        "    |> chamfer(distance = 2mm);\n"
    );
  });

  it("inserts a free-form primitive call as a new let body", () => {
    const plan = planRawStatement("", "sphere(radius = 5mm)");
    expect(plan.ok).toBe(true);
    if (!plan.ok) return;
    expect(plan.handle).toBe("sphere_1");
    expect(plan.statement).toBe("let sphere_1 = sphere(radius = 5mm);");
  });

  it("rejects unbalanced free-form DSL and unknown operators without touching the source", () => {
    const unbalanced = planRawStatement("let body = box();", "fillet(radius = 3mm");
    expect(unbalanced.ok).toBe(false);
    if (!unbalanced.ok) {
      expect(unbalanced.code).toBe("syntax");
      expect(unbalanced.reasonKey).toBe("cmd.line.unbalanced");
    }

    const unknown = planRawStatement("let body = box();", "flange(width = 10mm)");
    expect(unknown.ok).toBe(false);
    if (!unknown.ok) expect(unknown.code).toBe("unknown");
  });
});

describe("source-text helpers", () => {
  it("finds the last let handle and generates collision-free names", () => {
    expect(findLastHandleName("")).toBeNull();
    expect(findLastHandleName("let a = box();\nlet b = a |> fillet();")).toBe("b");
    expect(uniqueHandleName("let box_1 = box();", "box")).toBe("box_2");
    expect(uniqueHandleName("", "box")).toBe("box_1");
  });

  it("appends statements with exactly one semicolon and a trailing newline", () => {
    expect(appendStatement("", "let a = box();")).toBe("let a = box();\n");
    expect(appendStatement("let a = box();\n\n", "let b = a |> shell();")).toBe(
      "let a = box();\nlet b = a |> shell();\n"
    );
    const unbalanced = findUnbalancedBracket('fillet(target = edges(convex), radius = 2mm)');
    expect(unbalanced).toBeNull();
    expect(findUnbalancedBracket("fillet(radius = 2mm")).not.toBeNull();
    // Brackets inside string literals are ignored.
    expect(findUnbalancedBracket('helix(hand = "right)")')).toBeNull();
  });

  it("suggests the closest real operator for typos", () => {
    expect(suggestOperator("fillet)")).toBeNull();
    expect(suggestOperator("fllet")).toBe("fillet");
    expect(suggestOperator("hole")).toBe("drill_hole");
  });
});
