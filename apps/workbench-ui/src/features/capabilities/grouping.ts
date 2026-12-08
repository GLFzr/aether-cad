/**
 * AETHER-CAD · capability grouping (WP-G6)
 * ============================================================================
 * The tool *inventory* is whatever the server returns from `tools/list` — this
 * module never fabricates or filters it. It only **classifies** the returned
 * names into the six UI facets (plan §4: 建模 / 检查 / 交付 / 装配 / 逆向 /
 * 辅助). Unknown tools fall back to `utility`, so a future server tool still
 * appears in the panel instead of silently disappearing.
 * ============================================================================
 */

import type { McpInputSchema, McpSchemaProperty, McpToolDescriptor } from "../../api/mcpClient";
import type { StatusKind } from "../../design/contracts";
import type { CapabilitiesMessageKey } from "./messages";

/** Six capability facets used by the panel (plan §5 G6). */
export type CapabilityCategory =
  | "modeling"
  | "inspection"
  | "delivery"
  | "assembly"
  | "reverse"
  | "utility";

/** Facet order in the UI (frozen; "all" is rendered before this list). */
export const CAPABILITY_CATEGORIES: readonly CapabilityCategory[] = [
  "modeling",
  "inspection",
  "delivery",
  "assembly",
  "reverse",
  "utility",
] as const;

/**
 * Classification of the 29 tools the current kernel advertises.
 *
 * This is a *classification table*, not an inventory: the inventory is always
 * `tools/list`. A name not present here is classified by keyword hints below
 * and finally lands in `utility` — never dropped.
 */
const CATEGORY_BY_TOOL: Readonly<Record<string, CapabilityCategory>> = {
  // modeling
  aether_apply_code_patch: "modeling",
  aether_parameter_sweep: "modeling",
  aether_rollback_to_feature: "modeling",
  aether_query_topology_selector: "modeling",
  aether_play_constructive_animation: "modeling",
  aether_trigger_self_healing_loop: "modeling",
  // inspection / analysis
  aether_inspect_ast_and_params: "inspection",
  aether_audit_geometry_health: "inspection",
  aether_mass_properties: "inspection",
  aether_measure_spatial_distance: "inspection",
  aether_render_section_cut: "inspection",
  aether_evaluate_surface_continuity: "inspection",
  aether_render_zebra_and_curvature: "inspection",
  aether_check_dfm_manufacturability: "inspection",
  aether_run_fast_fea_static: "inspection",
  aether_optimize_topology_sdf: "inspection",
  // delivery
  aether_export_manufacturing_bundle: "delivery",
  aether_import_step: "delivery",
  aether_import_dxf: "delivery",
  aether_import_iges: "delivery",
  // assembly / mechanism
  aether_assemble_kinematic_joint: "assembly",
  aether_simulate_mechanism_motion: "assembly",
  // reverse engineering
  aether_decompile_step_to_dsl: "reverse",
  aether_fit_nurbs_from_point_cloud: "reverse",
  // utility
  aether_get_spatial_anchors: "utility",
  aether_render_multiview_vlm_sheet: "utility",
  aether_search_standard_parts: "utility",
  aether_git_commit_3d_snapshot: "utility",
  aether_git_visual_diff_branches: "utility",
};

/** Keyword fallback for tools the table above does not know yet. */
function keywordCategory(name: string): CapabilityCategory {
  const lower = name.toLowerCase();
  if (/(import|export|delivery|download)/.test(lower)) return "delivery";
  if (/(decompile|fit_nurbs|reverse|recogni[sz]e)/.test(lower)) return "reverse";
  if (/(assemble|assembly|mechanism|joint|kinematic)/.test(lower)) return "assembly";
  if (/(audit|inspect|measure|mass|section|continuity|curvature|zebra|dfm|fea)/.test(lower)) {
    return "inspection";
  }
  if (/(apply|patch|evaluate|rollback|pattern|boolean|fillet|chamfer|shell|sweep|loft)/.test(lower)) {
    return "modeling";
  }
  return "utility";
}

/** Classify one tool name into a facet (never drops a tool). */
export function categoryOfTool(toolName: string): CapabilityCategory {
  return CATEGORY_BY_TOOL[toolName] ?? keywordCategory(toolName);
}

/** One facet group of the panel. */
export interface CapabilityGroup {
  readonly category: CapabilityCategory;
  readonly tools: readonly McpToolDescriptor[];
}

/** Group the server-provided tools by facet, in canonical facet order. */
export function groupTools(tools: readonly McpToolDescriptor[]): CapabilityGroup[] {
  const buckets = new Map<CapabilityCategory, McpToolDescriptor[]>();
  for (const tool of tools) {
    const category = categoryOfTool(tool.name);
    const bucket = buckets.get(category);
    if (bucket) bucket.push(tool);
    else buckets.set(category, [tool]);
  }
  const groups: CapabilityGroup[] = [];
  for (const category of CAPABILITY_CATEGORIES) {
    const bucket = buckets.get(category);
    if (bucket && bucket.length > 0) {
      groups.push({ category, tools: bucket });
    }
  }
  return groups;
}

/** Required parameter names declared by the schema (empty when none). */
export function requiredParameters(tool: McpToolDescriptor): string[] {
  const required = tool.inputSchema?.required;
  if (!Array.isArray(required)) return [];
  return required.filter((name): name is string => typeof name === "string" && name.length > 0);
}

/** One row of the read-only parameter table. */
export interface ToolParameterRow {
  readonly name: string;
  readonly type: string;
  readonly required: boolean;
  readonly description: string;
}

function schemaTypeLabel(property: McpSchemaProperty | undefined): string {
  if (!property) return "unknown";
  const type = property.type;
  if (Array.isArray(type)) return type.join(" | ");
  if (typeof type === "string") return type;
  if (Array.isArray(property.enum)) return "enum";
  return "unknown";
}

/**
 * Flatten a tool's `inputSchema` into read-only rows.
 *
 * Exactly what the server declared: missing `description` stays empty (rendered
 * as "(the server provided no description)"), an unknown type is shown as
 * `unknown` rather than guessed.
 */
export function parameterRows(tool: McpToolDescriptor): ToolParameterRow[] {
  const schema: McpInputSchema = tool.inputSchema;
  const properties = schema?.properties ?? {};
  const required = new Set(requiredParameters(tool));
  const rows: ToolParameterRow[] = [];
  for (const name of Object.keys(properties).sort()) {
    const property = properties[name];
    rows.push({
      name,
      type: schemaTypeLabel(property),
      required: required.has(name),
      description: typeof property?.description === "string" ? property.description : "",
    });
  }
  return rows;
}

/** Compact one-line search text for a tool (name / description / required params). */
export function toolSearchText(tool: McpToolDescriptor): string {
  const required = requiredParameters(tool).join(" ");
  return `${tool.name} ${tool.description} ${required}`.toLowerCase();
}

/** Collapse whitespace in a description for a dense row. */
export function summarizeDescription(description: string, maxChars = 220): string {
  const normalized = description.replace(/\s+/g, " ").trim();
  if (normalized.length <= maxChars) return normalized;
  return `${normalized.slice(0, Math.max(0, maxChars - 1)).trimEnd()}…`;
}

/* ==========================================================================
 * Known capability boundaries (static, from the 05 research matrix)
 * ========================================================================== */

/**
 * One item of the static capability-boundary list.
 *
 * These are NOT tools and never appear in `tools/list`; they document what the
 * 05 capability matrix proves is unreachable from the product. The six-state
 * vocabulary requires `library-only` (implemented in a crate, product
 * unreachable) and `absent` (no implementation) instead of disguising them as
 * `refused` or `unknown`.
 */
export interface CapabilityBoundary {
  readonly id: string;
  readonly layer: Extract<StatusKind, "library-only" | "absent">;
  readonly name: string;
  readonly detailKey: CapabilitiesMessageKey;
  /** Static evidence reference (report section / decision id). */
  readonly evidence: string;
}

/** Static boundaries from `05_kernel_capability_matrix.md` §4–§6. */
export const CAPABILITY_BOUNDARIES: readonly CapabilityBoundary[] = [
  {
    id: "aether-fea",
    layer: "library-only",
    name: "aether-fea · true B-Rep mesh FEA",
    detailKey: "capabilities.boundary.fea.detail",
    evidence: "05 §4.6 · D-044",
  },
  {
    id: "assembly-bom",
    layer: "library-only",
    name: "Assembly / BOM / interference / DOF",
    detailKey: "capabilities.boundary.assembly.detail",
    evidence: "05 §4.5 · §2.2 #2 · evaluator.rs:134-161",
  },
  {
    id: "aether-standards",
    layer: "library-only",
    name: "aether-standards · 63-row catalogue",
    detailKey: "capabilities.boundary.standards.detail",
    evidence: "05 §1 · §4.6",
  },
  {
    id: "sheetmetal-unfold",
    layer: "library-only",
    name: "Sheet-metal flat pattern / bend",
    detailKey: "capabilities.boundary.sheetmetal.detail",
    evidence: "05 §4.3 · tools.rs:3743-3747",
  },
  {
    id: "mcp-resources-read",
    layer: "absent",
    name: "MCP resources/read · prompts/get",
    detailKey: "capabilities.boundary.mcp-resources.detail",
    evidence: "05 §2.5 · N2",
  },
  {
    id: "3dxml-parasolid-jt-obj",
    layer: "absent",
    name: "3DXML / Parasolid / JT / OBJ export",
    detailKey: "capabilities.boundary.3dxml.detail",
    evidence: "05 §4.4",
  },
  {
    id: "face-edge-measure",
    layer: "absent",
    name: "Face/edge distance · angle · radius measurement",
    detailKey: "capabilities.boundary.measure.detail",
    evidence: "05 §4.2 · P0-2",
  },
];
