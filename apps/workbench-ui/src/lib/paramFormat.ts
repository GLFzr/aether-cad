/**
 * AETHER-CAD · Parameter-row formatting (WP-G5)
 * ============================================================================
 * Display-only helpers for the parameter panel. They wrap the frozen
 * `NumberFormatSpec` entry point (`components/primitives/format.ts`, WP-G0) and
 * `lib/format.ts` (units) without changing either module:
 *
 *   - every parameter value is rendered through `NumberFormatSpec` with the
 *     frozen display precision (2 decimals) plus its unit suffix,
 *   - tolerances are only rendered from the contract pair
 *     (`tolerance_upper` / `tolerance_lower`); a parameter without a declared
 *     tolerance renders NOTHING (never "±0"),
 *   - `min` / `max` are slider hints, NOT specification limits (05 §6.2 H10 /
 *     S08). The panel therefore labels them "滑杆范围（非规格边界）"; this module
 *     only formats them, it never claims they are hard limits,
 *   - mutability is a three-state contract value; `CompoundExpression` is the
 *     only kind that cannot be rewritten through one literal span.
 */
import { formatNumber, type NumberFormatSpec } from "../components/primitives";
import type { ParamMutabilityKind, PhysicalUnit, UiParameterContract } from "../types/contracts";
import { unitSuffix } from "./format";

/** Display precision for parameter values (§5.2: 2 decimals + unit). */
export const PARAM_VALUE_PRECISION = 2;

/** Minimum / maximum decimals used for a tolerance pair. */
const TOLERANCE_MIN_DECIMALS = 2;
const TOLERANCE_MAX_DECIMALS = 4;

/** `NumberFormatSpec` for a parameter value: 2 decimals, unit suffix. */
export function paramNumberSpec(param: Pick<UiParameterContract, "unit">): NumberFormatSpec {
  return {
    unit: unitSuffix(param.unit),
    precision: PARAM_VALUE_PRECISION,
    spaceBeforeUnit: true,
  };
}

/** Render `value` with the parameter's unit (`120.00 mm`). */
export function formatParamValue(value: number, unit: PhysicalUnit): string {
  return formatNumber(value, paramNumberSpec({ unit }));
}

/** Render the contract's slider range (`60.00 – 250.00 mm`). */
export function formatParamRange(param: Pick<UiParameterContract, "min" | "max" | "unit">): string {
  const min = formatParamValue(param.min, param.unit);
  const max = formatParamValue(param.max, param.unit);
  return `${min} – ${max}`;
}

/** A tolerance pair rendered for the row badge. */
export interface FormattedParamTolerance {
  /** `±0.02` (symmetric) or `+0.02 / −0.01` (asymmetric). */
  readonly text: string;
  readonly symmetric: boolean;
  readonly upper: number;
  readonly lower: number;
}

/** Smallest number of decimals (2..4) that represents `value` exactly enough. */
export function decimalsForTolerance(value: number): number {
  if (!Number.isFinite(value)) return TOLERANCE_MIN_DECIMALS;
  let decimals = TOLERANCE_MIN_DECIMALS;
  while (decimals < TOLERANCE_MAX_DECIMALS && Math.abs(value * 10 ** decimals - Math.round(value * 10 ** decimals)) > 1e-9) {
    decimals += 1;
  }
  return decimals;
}

function formatToleranceMagnitude(value: number, decimals: number): string {
  // `unit: ""` is explicit: the frozen spec defaults to millimetres.
  return formatNumber(Math.abs(value), { precision: decimals, unit: "", spaceBeforeUnit: false });
}

/**
 * Format the PMI tolerance pair of a parameter.
 *
 * Returns `null` when the contract declares no tolerance — the row then shows
 * no tolerance badge at all instead of inventing a default band. A symmetric
 * band (`lower === -upper`) collapses to `±x`; one-sided bands keep the
 * missing side explicit (`+0` / `−0`).
 */
export function formatParamTolerance(
  upper?: number | null,
  lower?: number | null
): FormattedParamTolerance | null {
  const hasUpper = typeof upper === "number" && Number.isFinite(upper);
  const hasLower = typeof lower === "number" && Number.isFinite(lower);
  if (!hasUpper && !hasLower) return null;

  const upperValue = hasUpper ? (upper as number) : 0;
  const lowerValue = hasLower ? (lower as number) : 0;
  const decimals = Math.max(
    hasUpper ? decimalsForTolerance(upperValue) : 0,
    hasLower ? decimalsForTolerance(lowerValue) : 0,
    TOLERANCE_MIN_DECIMALS
  );

  if (hasUpper && hasLower && upperValue > 0 && Math.abs(upperValue + lowerValue) <= 1e-9) {
    return {
      text: `±${formatToleranceMagnitude(upperValue, decimals)}`,
      symmetric: true,
      upper: upperValue,
      lower: lowerValue,
    };
  }

  const upperText = hasUpper
    ? `${upperValue < 0 ? "−" : "+"}${formatToleranceMagnitude(upperValue, decimals)}`
    : "+0";
  const lowerText = hasLower
    ? `${lowerValue < 0 ? "−" : "+"}${formatToleranceMagnitude(lowerValue, decimals)}`
    : "−0";
  return {
    text: `${upperText} / ${lowerText}`,
    symmetric: false,
    upper: upperValue,
    lower: lowerValue,
  };
}

/** Tolerance of one contract parameter, or `null` when none is declared. */
export function parameterTolerance(param: UiParameterContract): FormattedParamTolerance | null {
  return formatParamTolerance(param.tolerance_upper, param.tolerance_lower);
}

/**
 * Whether the row may rewrite the value through `updateParameterValue`.
 *
 * `DirectLiteral` and `SingleParamRef` are editable (03 §5.3: a reference edit
 * is "cautious, it changes the referenced variable"); `CompoundExpression` is
 * read-only because one literal span cannot encode the expression.
 */
export function isParamEditable(kind: ParamMutabilityKind): boolean {
  // Whitelist, not blacklist: an unknown future kind must be treated as read-only
  // (the badge promises exactly that), never silently editable.
  return kind === "DirectLiteral" || kind === "SingleParamRef";
}

/** True when `value` lies in the contract range (used for inline validation). */
export function isValueOutsideParamRange(
  value: number,
  param: Pick<UiParameterContract, "min" | "max">
): boolean {
  if (!Number.isFinite(value)) return true;
  const tolerance = 1e-9;
  return value < param.min - tolerance || value > param.max + tolerance;
}
