/**
 * AETHER-CAD · Parameter panel selectors (WP-G5)
 * ============================================================================
 * Pure, React-free derivation of the parameter grid from the frozen
 * `UiParameterContract[]` slice of `cadStore`. Keeping this pure makes the
 * grouping / filtering / summary logic testable without rendering, and keeps
 * the panel itself free of data-shape knowledge.
 *
 * Nothing here invents fields: groups, labels, ranges and tolerances are read
 * straight from the contract produced by `aether_inspect_ast_and_params`.
 */
import type { UiParameterContract } from "../../types/contracts";
import { unitSuffix } from "../../lib/format";
import { isParamEditable } from "../../lib/paramFormat";

/** One collapsible group of parameters. */
export interface ParamGroupView {
  readonly group: string;
  readonly parameters: readonly UiParameterContract[];
  readonly editableCount: number;
  readonly readOnlyCount: number;
  readonly tolerancedCount: number;
}

/** Panel-level counts shown in the toolbar. */
export interface ParamSummary {
  readonly total: number;
  readonly groupCount: number;
  readonly editableCount: number;
  readonly readOnlyCount: number;
  readonly tolerancedCount: number;
  /** Distinct unit suffixes present in the program, in first-seen order. */
  readonly units: readonly string[];
}

/** Case-insensitive match over label, parameter name and group. */
export function matchesParamQuery(param: UiParameterContract, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return (
    param.label.toLowerCase().includes(needle) ||
    param.name.toLowerCase().includes(needle) ||
    param.group.toLowerCase().includes(needle)
  );
}

/** Filter parameters by the toolbar search string (empty query keeps all). */
export function filterParameters(
  parameters: readonly UiParameterContract[],
  query: string
): UiParameterContract[] {
  if (!query.trim()) return [...parameters];
  return parameters.filter((param) => matchesParamQuery(param, query));
}

function toGroupView(group: string, parameters: UiParameterContract[]): ParamGroupView {
  let editableCount = 0;
  let readOnlyCount = 0;
  let tolerancedCount = 0;
  for (const param of parameters) {
    if (isParamEditable(param.mutability_kind)) editableCount += 1;
    else readOnlyCount += 1;
    if (
      (typeof param.tolerance_upper === "number" && Number.isFinite(param.tolerance_upper)) ||
      (typeof param.tolerance_lower === "number" && Number.isFinite(param.tolerance_lower))
    ) {
      tolerancedCount += 1;
    }
  }
  return { group, parameters, editableCount, readOnlyCount, tolerancedCount };
}

/**
 * Group parameters by `contract.group`, preserving first-seen order.
 * A group always comes from the contract; an empty group name is kept as the
 * contract reports it (never renamed to "misc").
 */
export function groupParameters(
  parameters: readonly UiParameterContract[]
): ParamGroupView[] {
  const order: string[] = [];
  const buckets = new Map<string, UiParameterContract[]>();
  for (const param of parameters) {
    if (!buckets.has(param.group)) {
      buckets.set(param.group, []);
      order.push(param.group);
    }
    buckets.get(param.group)!.push(param);
  }
  return order.map((group) => toGroupView(group, buckets.get(group)!));
}

/** Filter first, then group — the shape the panel renders. */
export function groupFilteredParameters(
  parameters: readonly UiParameterContract[],
  query: string
): ParamGroupView[] {
  return groupParameters(filterParameters(parameters, query));
}

/** Toolbar counts over ALL parameters (search must not change the totals). */
export function summarizeParameters(
  parameters: readonly UiParameterContract[]
): ParamSummary {
  const groups = groupParameters(parameters);
  const units: string[] = [];
  let editableCount = 0;
  let readOnlyCount = 0;
  let tolerancedCount = 0;
  for (const param of parameters) {
    const suffix = unitSuffix(param.unit);
    if (!units.includes(suffix)) units.push(suffix);
    if (isParamEditable(param.mutability_kind)) editableCount += 1;
    else readOnlyCount += 1;
    if (
      (typeof param.tolerance_upper === "number" && Number.isFinite(param.tolerance_upper)) ||
      (typeof param.tolerance_lower === "number" && Number.isFinite(param.tolerance_lower))
    ) {
      tolerancedCount += 1;
    }
  }
  return {
    total: parameters.length,
    groupCount: groups.length,
    editableCount,
    readOnlyCount,
    tolerancedCount,
    units,
  };
}
