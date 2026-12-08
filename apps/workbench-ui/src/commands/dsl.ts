/**
 * AETHER-CAD · DSL capability table + statement insertion (WP-G2)
 * ============================================================================
 * The product *is* a text DSL, so the honest source of truth for every modeling
 * command is the evaluator, not the UI. This module encodes the capability table
 * of `docs/evidence/gui_research/05_kernel_capability_matrix.md` §3.3 (the 29
 * operator names plus their aliases, with real parameter names) and §3.8 (the
 * four operators the kernel explicitly refuses).
 *
 * Rules enforced here (quality red line: never fabricate):
 *  - an unknown operator is rejected with the honest "DSL does not support X"
 *    message — nothing is ever inserted,
 *  - an explicitly refused operator (`sheetmetal_flange`, `route_tube_ybc`,
 *    `unfold_dxf`, `export_stp`) is rejected with its backend reason,
 *  - a feature operator that needs an upstream solid is only planned when the
 *    source already has a `let` pipeline to continue,
 *  - a primitive inserts a real `let <handle> = <op>(…);` statement, while a
 *    feature appends `|> <op>(…)` to the LAST pipeline — `let b = a |> op(…)`
 *    is not valid AetherScript (the kernel parses `a` as a zero-arg operation
 *    and refuses it), see {@link appendPipelineStep},
 *  - parameter names come from `crates/aether-lang/src/evaluator.rs`.
 *
 * Verified against source where the research report is terse:
 *  - `nurbs_patch` / `nurbs_surface` take `points`, `nu`, `nv` (optional
 *    `degree_u/degree_v/knots_u/knots_v/weights`), NOT a `control_net` argument
 *    (`evaluator.rs:1154-1180`). The 05 report's "control_net（必填）" is a
 *    shorthand; the templates below use the real argument names.
 */
import type { CommandTextKey } from "./types";

/** How an operator relates to the current pipeline handle. */
export type DslOperatorKind = "primitive" | "feature";

/** One real DSL operator (primary name; aliases are extra lookup keys). */
export interface DslOperatorDef {
  readonly name: string;
  readonly aliases: readonly string[];
  readonly kind: DslOperatorKind;
  /** True when the evaluator requires a current handle (`cur_handle.ok_or(…)`). */
  readonly needsUpstream: boolean;
  /** Signature summary from 05 §3.3 (kept for completion/tooltips). */
  readonly signature: string;
  /** Parameter names accepted by the evaluator (Tab completion). */
  readonly params: readonly string[];
  /** Build the call body; `null` means "cannot be built without upstream". */
  readonly buildBody: (base: string | null) => string | null;
  /** Honest caveat shown after insertion / in tooltips. */
  readonly noteKey?: CommandTextKey;
}

/**
 * The 29 real operators (05 §3.3) with their aliases. Order follows the report
 * so a reviewer can diff this table against it line by line.
 */
export const DSL_OPERATORS: readonly DslOperatorDef[] = [
  {
    name: "box",
    aliases: [],
    kind: "primitive",
    needsUpstream: false,
    signature: "box(dx = 100mm, dy = 80mm, dz = 50mm)",
    params: ["dx", "dy", "dz"],
    buildBody: () => "box(dx = 100mm, dy = 80mm, dz = 50mm)",
  },
  {
    name: "extrude",
    aliases: [],
    kind: "primitive",
    needsUpstream: false,
    signature: "extrude(sketch = \"\", distance = 50mm, draft = 0°, origin, normal)",
    params: ["sketch", "distance", "draft", "origin", "normal", "width", "depth"],
    buildBody: () => "extrude(distance = 50mm, width = 100mm, depth = 80mm)",
  },
  {
    name: "revolve",
    aliases: [],
    kind: "primitive",
    needsUpstream: false,
    signature: "revolve(sketch = \"\", angle = 360°, axis_origin, axis)",
    params: ["sketch", "angle", "axis_origin", "axis", "inner_radius", "outer_radius", "height"],
    buildBody: () => "revolve(inner_radius = 10mm, outer_radius = 30mm, height = 40mm)",
  },
  {
    name: "sweep",
    aliases: [],
    kind: "primitive",
    needsUpstream: false,
    signature: "sweep(width = 12mm, height = 8mm, length = 80mm, bend_offset = 25mm)",
    params: ["width", "height", "length", "bend_offset"],
    buildBody: () => "sweep(width = 12mm, height = 8mm, length = 80mm)",
    noteKey: "cmd.note.sweep",
  },
  {
    name: "cylinder",
    aliases: [],
    kind: "primitive",
    needsUpstream: false,
    signature: "cylinder(radius = 10mm, height = 50mm, center, axis)",
    params: ["radius", "height", "center", "axis"],
    buildBody: () => "cylinder(radius = 10mm, height = 50mm)",
  },
  {
    name: "sphere",
    aliases: [],
    kind: "primitive",
    needsUpstream: false,
    signature: "sphere(radius = 20mm, center = [0, 0, 0])",
    params: ["radius", "center"],
    buildBody: () => "sphere(radius = 20mm)",
  },
  {
    name: "cone",
    aliases: ["frustum"],
    kind: "primitive",
    needsUpstream: false,
    signature: "cone(r1 = 20mm, r2 = 0mm, height = 50mm, center, axis)",
    params: ["r1", "r2", "height", "center", "axis"],
    buildBody: () => "cone(r1 = 20mm, r2 = 0mm, height = 50mm)",
  },
  {
    name: "torus",
    aliases: [],
    kind: "primitive",
    needsUpstream: false,
    signature: "torus(major_radius = 40mm, minor_radius = 10mm, center, axis)",
    params: ["major_radius", "minor_radius", "center", "axis"],
    buildBody: () => "torus(major_radius = 40mm, minor_radius = 10mm)",
  },
  {
    name: "nurbs_patch",
    aliases: [],
    kind: "primitive",
    needsUpstream: false,
    signature: "nurbs_patch(points = [[x,y,z], …], nu, nv, degree_u = 2, degree_v = 2, thickness = 1mm)",
    params: ["points", "nu", "nv", "degree_u", "degree_v", "knots_u", "knots_v", "weights", "thickness"],
    // A degree-2 patch needs (degree + 1) = 3 poles per direction; `uniform_clamped_knots`
    // rejects a 2x2 net with "a degree-2 patch needs at least 3 control points, got 2"
    // (W9 / A3: the 曲面 command inserted a body the kernel could never evaluate). The
    // default is now a feasible 3x3 control net (nu = nv = 3, degree 2).
    buildBody: () =>
      "nurbs_patch(points = [[0mm, 0mm, 0mm], [30mm, 0mm, 6mm], [60mm, 0mm, 0mm], " +
      "[0mm, 20mm, 6mm], [30mm, 20mm, 12mm], [60mm, 20mm, 6mm], " +
      "[0mm, 40mm, 0mm], [30mm, 40mm, 6mm], [60mm, 40mm, 0mm]], nu = 3, nv = 3, thickness = 1mm)",
    noteKey: "cmd.note.nurbs",
  },
  {
    name: "nurbs_surface",
    aliases: [],
    kind: "primitive",
    needsUpstream: false,
    signature: "nurbs_surface(points = [[x,y,z], …], nu, nv, degree_u = 2, degree_v = 2)",
    params: ["points", "nu", "nv", "degree_u", "degree_v", "knots_u", "knots_v", "weights"],
    buildBody: () =>
      "nurbs_surface(points = [[0mm, 0mm, 0mm], [30mm, 0mm, 6mm], [60mm, 0mm, 0mm], " +
      "[0mm, 20mm, 6mm], [30mm, 20mm, 12mm], [60mm, 20mm, 6mm], " +
      "[0mm, 40mm, 0mm], [30mm, 40mm, 6mm], [60mm, 40mm, 0mm]], nu = 3, nv = 3)",
    noteKey: "cmd.note.nurbs",
  },
  {
    name: "gear",
    aliases: ["involute_gear"],
    kind: "primitive",
    needsUpstream: false,
    signature:
      "gear(module = 2mm, teeth = 20, pressure_angle = 20°, width = 10mm, bore = 0mm, profile_shift = 0, backlash = 0mm)",
    params: ["module", "teeth", "pressure_angle", "width", "bore", "profile_shift", "backlash"],
    buildBody: () => "gear(module = 2mm, teeth = 20, width = 10mm)",
    noteKey: "cmd.note.gear",
  },
  {
    name: "helix",
    aliases: ["helical_sweep"],
    kind: "primitive",
    needsUpstream: false,
    signature:
      "helix(coil_radius = 20mm, profile_radius = 3mm, segments = 96, pitch = 10mm, turns = 3, hand = \"right\")",
    params: ["coil_radius", "profile_radius", "segments", "pitch", "turns", "hand"],
    buildBody: () => "helix(coil_radius = 20mm, profile_radius = 3mm, pitch = 10mm, turns = 3)",
  },
  {
    name: "thread",
    aliases: ["metric_thread"],
    kind: "primitive",
    needsUpstream: false,
    signature: "thread(diameter = 8mm, pitch = 1.25mm, length = 5mm, hand = \"right\")",
    params: ["diameter", "pitch", "length", "hand"],
    buildBody: () => "thread(diameter = 8mm, pitch = 1.25mm, length = 5mm)",
    noteKey: "cmd.note.thread",
  },
  {
    name: "boolean_union",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "boolean_union(dx = 30mm, dy = 30mm, dz = 20mm, center)  [base = upstream handle, tool = built-in box]",
    params: ["base", "tool", "dx", "dy", "dz", "center"],
    buildBody: () => "boolean_union(dx = 30mm, dy = 30mm, dz = 20mm)",
    noteKey: "cmd.note.boolean",
  },
  {
    name: "boolean_intersect",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature:
      "boolean_intersect(radius = 40mm, depth = 80mm, center = [50, 40, -10])  [base = upstream handle, tool = built-in cylinder]",
    params: ["base", "tool", "radius", "depth", "center"],
    buildBody: () => "boolean_intersect(radius = 40mm, depth = 80mm, center = [50mm, 40mm, -10mm])",
    noteKey: "cmd.note.boolean",
  },
  {
    name: "boolean_subtract",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "boolean_subtract(center = [50, 40, 0], diameter = 20mm, depth = 60mm, axis)",
    params: ["base", "tool", "center", "diameter", "radius", "depth", "axis"],
    buildBody: () => "boolean_subtract(center = [50mm, 40mm, 0mm], diameter = 20mm, depth = 60mm)",
    noteKey: "cmd.note.boolean",
  },
  {
    name: "drill_hole",
    aliases: ["hole_wizard"],
    kind: "feature",
    needsUpstream: true,
    signature: "drill_hole(center = [50, 40, 0], diameter = 20mm, depth = 60mm, axis)  — thread 参数非空是显式错误",
    params: ["center", "diameter", "radius", "depth", "axis"],
    buildBody: () => "drill_hole(center = [50mm, 40mm, 0mm], diameter = 20mm, depth = 60mm)",
  },
  {
    name: "counterbore",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature:
      "counterbore(center = [50, 40, 0], cbore_diam = 20mm, cbore_depth = 8mm, bore_diam = 10mm, bore_depth = 50mm)",
    params: ["center", "cbore_diam", "cbore_depth", "bore_diam", "bore_depth"],
    buildBody: () =>
      "counterbore(center = [50mm, 40mm, 0mm], cbore_diam = 20mm, cbore_depth = 8mm, bore_diam = 10mm, bore_depth = 50mm)",
  },
  {
    name: "pattern_circular",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "pattern_circular(count = 6 (≤32), pcd = 80mm, hole_diam = 8mm, center = [50,40,0], depth = 55mm)",
    params: ["count", "pcd", "hole_diam", "center", "depth"],
    buildBody: () =>
      "pattern_circular(count = 6, pcd = 80mm, hole_diam = 8mm, center = [50mm, 40mm, 0mm], depth = 55mm)",
  },
  {
    name: "linear_pattern",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature:
      "linear_pattern(count_x = 3 (≤16), count_y = 1 (≤16), spacing_x = 25, spacing_y = 25, hole_diam = 6mm, origin = [20,20,0], depth = 55mm)",
    params: ["count_x", "count_y", "spacing_x", "spacing_y", "hole_diam", "origin", "depth"],
    buildBody: () =>
      "linear_pattern(count_x = 3, count_y = 1, spacing_x = 25mm, spacing_y = 25mm, hole_diam = 6mm, origin = [20mm, 20mm, 0mm], depth = 55mm)",
  },
  {
    name: "mirror",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "mirror(plane_origin = [0,0,0], plane_normal = [1,0,0])",
    params: ["plane_origin", "plane_normal"],
    buildBody: () => "mirror(plane_origin = [0mm, 0mm, 0mm], plane_normal = [1mm, 0mm, 0mm])",
  },
  {
    name: "translate",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "translate(dx = 0, dy = 0, dz = 0)",
    params: ["dx", "dy", "dz"],
    buildBody: () => "translate(dx = 10mm, dy = 0mm, dz = 0mm)",
  },
  {
    name: "rotate",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "rotate(axis = \"z\", angle = 0°)",
    params: ["axis", "angle"],
    buildBody: () => 'rotate(axis = "z", angle = 90)',
  },
  {
    name: "scale",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "scale(factor = 1.0)",
    params: ["factor"],
    buildBody: () => "scale(factor = 2.0)",
  },
  {
    name: "rib",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "rib(thickness = 6mm, length = 40mm, height = 25mm, origin = [20,37,50])",
    params: ["thickness", "length", "height", "origin"],
    buildBody: () => "rib(thickness = 6mm, length = 40mm, height = 25mm, origin = [20mm, 37mm, 50mm])",
  },
  {
    name: "fillet",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "fillet(target = <selector>, radius = 2mm)  — 实测不变：体积必须减少、半径必须≈请求值",
    params: ["target", "radius"],
    buildBody: () => "fillet(target = edges(convex && axis_max(+Z)), radius = 2mm)",
  },
  {
    name: "chamfer",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "chamfer(target = <selector>, distance = 1.5mm)",
    params: ["target", "distance"],
    buildBody: () => "chamfer(target = edges(convex && axis_max(+Z)), distance = 1.5mm)",
  },
  {
    name: "shell",
    aliases: [],
    kind: "feature",
    needsUpstream: true,
    signature: "shell(open_faces = <selector>, thickness = 2mm)",
    params: ["open_faces", "thickness"],
    buildBody: () => "shell(open_faces = faces(normal ~ +Z), thickness = 2mm)",
    noteKey: "cmd.note.shell",
  },
  {
    name: "loft_g3",
    aliases: ["blend_surface"],
    kind: "feature",
    needsUpstream: false,
    signature: "loft_g3(width = 100mm, depth = 60mm, height = 40mm, taper = 0.65)",
    params: ["width", "depth", "height", "taper"],
    buildBody: () => "loft_g3(width = 100mm, depth = 60mm, height = 40mm)",
    noteKey: "cmd.note.loft",
  },
] as const;

/** Operators the DSL explicitly refuses (05 §3.8) — never insertable. */
export interface DslRefusedOperator {
  readonly name: string;
  /** Why the backend refuses it (localized through `reasonKey`). */
  readonly reasonKey: CommandTextKey;
  /** Documented alternative from 05 §3.8. */
  readonly alternative: string;
}

/** The four explicit refusals (05 §3.8). */
export const DSL_REFUSED_OPERATORS: readonly DslRefusedOperator[] = [
  {
    name: "sheetmetal_flange",
    reasonKey: "cmd.refused.sheetmetalFlange",
    alternative: "extrude + boolean_union, or the assembly sheet-metal API",
  },
  {
    name: "route_tube_ybc",
    reasonKey: "cmd.refused.routeTubeYbc",
    alternative: "sweep with an explicit path",
  },
  {
    name: "unfold_dxf",
    reasonKey: "cmd.refused.unfoldDxf",
    alternative: "STEP delivery or the assembly sheet-metal API",
  },
  {
    name: "export_stp",
    reasonKey: "cmd.refused.exportStp",
    alternative: "the delivery endpoint /api/export/stp",
  },
] as const;

const OPERATORS_BY_NAME: ReadonlyMap<string, DslOperatorDef> = new Map(
  DSL_OPERATORS.flatMap((operator) =>
    [operator.name, ...operator.aliases].map((name) => [name, operator] as const)
  )
);

const REFUSED_BY_NAME: ReadonlyMap<string, DslRefusedOperator> = new Map(
  DSL_REFUSED_OPERATORS.map((entry) => [entry.name, entry])
);

/** All operator names + aliases, sorted (Tab completion / diagnostics). */
export const DSL_COMPLETION_NAMES: readonly string[] = [...OPERATORS_BY_NAME.keys()].sort();

/** True when the name is a real operator or alias. */
export function isKnownOperator(name: string): boolean {
  return OPERATORS_BY_NAME.has(name.toLowerCase());
}

/** True when the name is one of the explicit refusals. */
export function isRefusedOperator(name: string): boolean {
  return REFUSED_BY_NAME.has(name.toLowerCase());
}

/** Look up an operator (canonical or alias); `null` when unknown. */
export function lookupOperator(name: string): DslOperatorDef | null {
  return OPERATORS_BY_NAME.get(name.trim().toLowerCase()) ?? null;
}

/** Look up a refusal; `null` when the operator is not in the refusal table. */
export function lookupRefusedOperator(name: string): DslRefusedOperator | null {
  return REFUSED_BY_NAME.get(name.trim().toLowerCase()) ?? null;
}

/* ==========================================================================
 * Source-text helpers
 * ========================================================================== */

/** Extract the last named handle (`let name = …`) from the source, or null. */
export function findLastHandleName(source: string): string | null {
  const pattern = /\blet\s+([A-Za-z_][A-Za-z0-9_]*)\s*=/g;
  let match: RegExpExecArray | null;
  let last: string | null = null;
  while ((match = pattern.exec(source)) !== null) {
    last = match[1];
  }
  return last;
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * A handle name that does not collide with the source.
 * `fillet` → `fillet_1`, `fillet_2`, … (skips names already used anywhere).
 */
export function uniqueHandleName(source: string, stem: string): string {
  const base = stem.replace(/[^A-Za-z0-9_]/g, "_").replace(/^(\d)/, "op_$1") || "op";
  let index = 1;
  while (new RegExp(`\\b${escapeRegExp(base)}_${index}\\b`).test(source)) {
    index += 1;
  }
  return `${base}_${index}`;
}

/** Append a statement to the source, preserving `;` line semantics. */
export function appendStatement(source: string, statement: string): string {
  const body = statement.trim().replace(/;+$/, "");
  const trimmedSource = source.replace(/\s+$/, "");
  if (trimmedSource.length === 0) return `${body};\n`;
  return `${trimmedSource}\n${body};\n`;
}

/**
 * Bracket balance check that ignores double-quoted string literals.
 * Returns `null` when balanced, otherwise a short English diagnostic.
 */
export function findUnbalancedBracket(text: string): string | null {
  const stack: string[] = [];
  const pairs: Record<string, string> = { ")": "(", "]": "[", "}": "{" };
  let inString = false;
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (char === '"') {
      inString = !inString;
      continue;
    }
    if (inString) continue;
    if (char === "(" || char === "[" || char === "{") {
      stack.push(char);
    } else if (char === ")" || char === "]" || char === "}") {
      const open = stack.pop();
      if (open !== pairs[char]) return `unexpected "${char}" at ${index}`;
    }
  }
  if (inString) return "unterminated string literal";
  if (stack.length > 0) return `unclosed "${stack[stack.length - 1]}"`;
  return null;
}

/* ==========================================================================
 * Insertion planning
 * ========================================================================== */

/** Failure of a planned insertion; `reasonKey` + `vars` feed `commandText`. */
export interface DslInsertFailure {
  readonly ok: false;
  readonly code: "unknown" | "refused" | "no-upstream" | "syntax" | "empty";
  readonly reasonKey: CommandTextKey;
  readonly vars: Readonly<Record<string, string>>;
  /** Optional "did you mean" operator. */
  readonly suggestion?: string;
}

/** Successful insertion plan: the statement, the new source, the handle. */
export interface DslInsertSuccess {
  readonly ok: true;
  /** Canonical operator name. */
  readonly operator: string;
  /**
   * Handle the edit belongs to: the `let` name created for a new body, or the
   * existing pipeline handle a feature step was appended to.
   */
  readonly handle: string;
  /**
   * Inserted text: a full `let …;` statement for a new body, or the `|> op(…);`
   * step appended to the last pipeline for a feature operator.
   */
  readonly statement: string;
  /** New full source text (not yet written to the store). */
  readonly source: string;
  readonly noteKey?: CommandTextKey;
}

/** Result of planning one DSL insertion. */
export type DslInsertPlan = DslInsertSuccess | DslInsertFailure;

function failure(
  code: DslInsertFailure["code"],
  reasonKey: CommandTextKey,
  vars: Record<string, string> = {},
  suggestion?: string
): DslInsertFailure {
  return { ok: false, code, reasonKey, vars, ...(suggestion ? { suggestion } : {}) };
}

/** Levenshtein distance (tiny; only used for "did you mean"). */
function editDistance(a: string, b: string): number {
  const rows = a.length + 1;
  const cols = b.length + 1;
  const grid: number[][] = Array.from({ length: rows }, () => new Array<number>(cols).fill(0));
  for (let i = 0; i < rows; i += 1) grid[i][0] = i;
  for (let j = 0; j < cols; j += 1) grid[0][j] = j;
  for (let i = 1; i < rows; i += 1) {
    for (let j = 1; j < cols; j += 1) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      grid[i][j] = Math.min(grid[i - 1][j] + 1, grid[i][j - 1] + 1, grid[i - 1][j - 1] + cost);
    }
  }
  return grid[rows - 1][cols - 1];
}

/** Best "did you mean" candidate for an unknown operator, or null. */
export function suggestOperator(name: string): string | null {
  const needle = name.trim().toLowerCase().replace(/[^a-z0-9_].*$/, "");
  if (needle.length === 0) return null;
  const known = DSL_COMPLETION_NAMES;
  if (needle === "hole" || needle === "hole(") {
    // The task brief writes `hole(`, but the real operator is `drill_hole`.
    return "drill_hole";
  }
  let best: { name: string; distance: number } | null = null;
  for (const candidate of known) {
    const distance = editDistance(needle, candidate);
    if (distance === 0) return null; // already a real operator — nothing to suggest
    if (distance <= Math.max(2, Math.floor(needle.length / 3)) && (!best || distance < best.distance)) {
      best = { name: candidate, distance };
    }
  }
  return best?.name ?? null;
}

/**
 * Locate the last `let` pipeline of a module: its handle name and the index of
 * the `;` that terminates the statement. Feature commands continue THIS
 * pipeline (see {@link appendPipelineStep}).
 */
export interface LastPipelineSpan {
  readonly varName: string;
  /** Byte index where the `let` statement starts. */
  readonly start: number;
  /** Byte index of the `;` that ends the statement. */
  readonly semiIndex: number;
}

/** Index of the first `;` at bracket depth 0 after `from`, or -1. */
function statementSemiIndex(source: string, from: number): number {
  let depth = 0;
  let inString = false;
  for (let index = from; index < source.length; index += 1) {
    const char = source[index];
    if (inString) {
      if (char === "\\") {
        index += 1;
      } else if (char === '"') {
        inString = false;
      }
      continue;
    }
    if (char === '"') {
      inString = true;
    } else if (char === "(" || char === "[") {
      depth += 1;
    } else if (char === ")" || char === "]") {
      depth = Math.max(0, depth - 1);
    } else if (char === ";" && depth === 0) {
      return index;
    }
  }
  return -1;
}

/** The last `let` pipeline declaration, or null when there is none. */
export function findLastPipeline(source: string): LastPipelineSpan | null {
  const pattern = /\blet\s+([A-Za-z_][A-Za-z0-9_]*)\s*=/g;
  let match: RegExpExecArray | null;
  let last: LastPipelineSpan | null = null;
  while ((match = pattern.exec(source)) !== null) {
    const semiIndex = statementSemiIndex(source, match.index + match[0].length);
    if (semiIndex >= 0) {
      last = { varName: match[1], start: match.index, semiIndex };
    }
  }
  return last;
}

/**
 * Append one feature step to the last pipeline of the module.
 *
 * AetherScript pipelines chain CALLS within a single `let`:
 *
 *     let plate = box(dx = 120mm, …)
 *         |> drill_hole(center = [50mm, 40mm, 0mm], …);
 *
 * A named solid can only be referenced as a *call argument* (`base = plate`),
 * never as a pipeline head: `let b = plate |> drill_hole(…)` parses `plate` as
 * a zero-argument operation and the evaluator refuses it with
 * `Unsupported AetherScript pipeline operation 'plate'` (verified against the
 * kernel: 422 for that form, 200 for the appended form). Feature commands
 * therefore extend the current pipeline instead of starting a new one.
 */
function appendPipelineStep(
  source: string,
  pipeline: LastPipelineSpan,
  body: string
): { source: string; statement: string } {
  const step = `    |> ${body}`;
  const nextSource = `${source.slice(0, pipeline.semiIndex)}\n${step}${source.slice(pipeline.semiIndex)}`;
  return { source: nextSource, statement: `|> ${body};` };
}

/**
 * Plan a catalog-style insertion: "append the operator's default statement".
 * `source` is the current draft text (the caller reads it from the store).
 */
export function planOperatorInsert(source: string, operatorName: string): DslInsertPlan {
  const rawName = operatorName.trim().toLowerCase();
  if (rawName.length === 0) {
    return failure("empty", "cmd.line.unknownOperator", { op: operatorName });
  }
  const refused = lookupRefusedOperator(rawName);
  if (refused) {
    return failure("refused", refused.reasonKey, { op: refused.name });
  }
  const operator = lookupOperator(rawName);
  if (!operator) {
    const suggestion = suggestOperator(rawName);
    return failure("unknown", "cmd.line.unknownOperator", { op: operatorName }, suggestion ?? undefined);
  }
  if (operator.needsUpstream) {
    const pipeline = findLastPipeline(source);
    if (!pipeline) {
      return failure("no-upstream", "cmd.line.noUpstream", { op: operator.name });
    }
    const body = operator.buildBody(pipeline.varName);
    if (body === null) {
      return failure("no-upstream", "cmd.line.noUpstream", { op: operator.name });
    }
    const appended = appendPipelineStep(source, pipeline, body);
    return {
      ok: true,
      operator: operator.name,
      handle: pipeline.varName,
      statement: appended.statement,
      source: appended.source,
      ...(operator.noteKey ? { noteKey: operator.noteKey } : {}),
    };
  }
  const body = operator.buildBody(null);
  if (body === null) {
    return failure("no-upstream", "cmd.line.noUpstream", { op: operator.name });
  }
  const handle = uniqueHandleName(source, operator.name);
  // A primitive starts a new body: `let box_1 = box(…);`.
  const statement = `let ${handle} = ${body};`;
  return {
    ok: true,
    operator: operator.name,
    handle,
    statement,
    source: appendStatement(source, statement),
    ...(operator.noteKey ? { noteKey: operator.noteKey } : {}),
  };
}

/**
 * Plan a free-form DSL line typed into the viewport command line.
 * The line must be a single operator call (`fillet(target = …, radius = 3mm)`);
 * anything else is rejected before touching the source.
 */
export function planRawStatement(source: string, text: string): DslInsertPlan {
  const input = text.trim().replace(/;+$/, "").trim();
  if (input.length === 0) return failure("empty", "cmd.line.unknownOperator", { op: text });
  const match = /^([A-Za-z_][A-Za-z0-9_]*)\s*\(/.exec(input);
  if (!match) {
    return failure("syntax", "cmd.line.unknownCommand", { name: input.slice(0, 32) });
  }
  const name = match[1].toLowerCase();
  const unbalanced = findUnbalancedBracket(input);
  if (unbalanced) {
    return failure("syntax", "cmd.line.unbalanced", { text: input });
  }
  const refused = lookupRefusedOperator(name);
  if (refused) {
    return failure("refused", refused.reasonKey, { op: refused.name });
  }
  const operator = lookupOperator(name);
  if (!operator) {
    const suggestion = suggestOperator(name);
    return failure("unknown", "cmd.line.unknownOperator", { op: name }, suggestion ?? undefined);
  }
  const base = findLastHandleName(source);
  if (operator.needsUpstream && !base) {
    return failure("no-upstream", "cmd.line.noUpstream", { op: operator.name });
  }
  if (!input.endsWith(")")) {
    return failure("syntax", "cmd.line.unbalanced", { text: input });
  }
  if (operator.needsUpstream) {
    const pipeline = findLastPipeline(source);
    if (!pipeline) {
      return failure("no-upstream", "cmd.line.noUpstream", { op: operator.name });
    }
    const appended = appendPipelineStep(source, pipeline, input);
    return {
      ok: true,
      operator: operator.name,
      handle: pipeline.varName,
      statement: appended.statement,
      source: appended.source,
      ...(operator.noteKey ? { noteKey: operator.noteKey } : {}),
    };
  }
  const handle = uniqueHandleName(source, operator.name);
  // A primitive starts a new body; `input` is the whole call as typed.
  const statement = `let ${handle} = ${input};`;
  return {
    ok: true,
    operator: operator.name,
    handle,
    statement,
    source: appendStatement(source, statement),
    ...(operator.noteKey ? { noteKey: operator.noteKey } : {}),
  };
}

/** Detect whether a line starts with a known DSL operator call. */
export function looksLikeDslLine(text: string): boolean {
  const match = /^\s*([A-Za-z_][A-Za-z0-9_]*)\s*\(/.exec(text);
  if (!match) return false;
  const name = match[1].toLowerCase();
  return isKnownOperator(name) || isRefusedOperator(name);
}

/** Operator names for Tab completion (canonical names first, then aliases). */
export function operatorCompletionNames(): readonly string[] {
  return [...new Set(DSL_OPERATORS.flatMap((operator) => [operator.name, ...operator.aliases]))];
}
