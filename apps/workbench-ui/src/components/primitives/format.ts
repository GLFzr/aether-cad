/**
 * AETHER-CAD · Number formatting / parsing entry point
 * ---------------------------------------------------------------------------
 * Implements the frozen `NumberFormatSpec` contract from design/contracts.ts.
 * Every numeric field, table cell, tooltip and status readout goes through this
 * module so units, precision and clamping behave identically across the UI.
 */
import {
  DEFAULT_NUMBER_FORMAT_SPEC,
  type NumberFormatSpec,
  type NumberFormatter,
} from "../../design/contracts";

/** Fully resolved spec (no optional fields) used internally. */
type ResolvedSpec = Required<
  Pick<
    NumberFormatSpec,
    | "unit"
    | "precision"
    | "min"
    | "max"
    | "step"
    | "factor"
    | "trimTrailingZeros"
    | "spaceBeforeUnit"
    | "showSign"
  >
> & {
  min: number | null;
  max: number | null;
};

/** Merge caller spec onto the canonical defaults. */
export function resolveNumberFormatSpec(spec?: NumberFormatSpec): ResolvedSpec {
  const merged = { ...DEFAULT_NUMBER_FORMAT_SPEC, ...spec };
  const precision = Math.min(9, Math.max(0, Math.trunc(merged.precision ?? 2)));
  return {
    unit: merged.unit ?? "",
    precision,
    min: merged.min ?? null,
    max: merged.max ?? null,
    step: merged.step && merged.step > 0 ? merged.step : 0.1,
    factor: merged.factor && Number.isFinite(merged.factor) ? merged.factor : 1,
    trimTrailingZeros: Boolean(merged.trimTrailingZeros),
    spaceBeforeUnit: merged.spaceBeforeUnit !== false,
    showSign: Boolean(merged.showSign),
  };
}

/** Clamp `value` into `[min, max]` (either bound may be null). */
export function clampNumber(
  value: number,
  min?: number | null,
  max?: number | null
): number {
  if (!Number.isFinite(value)) return min ?? 0;
  let next = value;
  if (typeof min === "number" && next < min) next = min;
  if (typeof max === "number" && next > max) next = max;
  return next;
}

/** Round to the precision of the spec without float artefacts (12.345 → 12.35). */
export function roundToPrecision(value: number, precision: number): number {
  const factor = 10 ** Math.min(9, Math.max(0, Math.trunc(precision)));
  return Math.round((value + Number.EPSILON) * factor) / factor;
}

/** Quantise a value onto the spec's step grid (used by steppers / scrubbing). */
export function quantizeToStep(
  value: number,
  step: number,
  origin: number = 0
): number {
  if (!Number.isFinite(value) || !(step > 0)) return value;
  return origin + Math.round((value - origin) / step) * step;
}

/**
 * Format a number according to a `NumberFormatSpec`.
 * Non-finite input renders an em dash — never "NaN", never "Infinity".
 */
export const formatNumber: NumberFormatter = (value, spec) => {
  const resolved = resolveNumberFormatSpec(spec);
  if (!Number.isFinite(value)) return "—";

  const scaled = clampNumber(value * resolved.factor, resolved.min, resolved.max);
  let text = scaled.toFixed(resolved.precision);
  if (resolved.trimTrailingZeros && text.includes(".")) {
    text = text.replace(/0+$/, "").replace(/\.$/, "");
  }
  if (resolved.showSign && Number(text) > 0) {
    text = `+${text}`;
  }
  if (!resolved.unit) return text;
  return resolved.spaceBeforeUnit ? `${text} ${resolved.unit}` : `${text}${resolved.unit}`;
};

/**
 * Parse user input into a number.
 * Tolerates: surrounding whitespace, thousands separators, a trailing unit
 * suffix (e.g. "12.5 mm"), and the Unicode minus U+2212.
 * Returns `null` when the text is not a number (callers keep the previous value).
 */
export function parseNumericInput(raw: string, spec?: NumberFormatSpec): number | null {
  if (typeof raw !== "string") return null;
  const resolved = resolveNumberFormatSpec(spec);
  let text = raw.trim().replace(/\u2212/g, "-").replace(/,/g, "");
  if (resolved.unit) {
    const suffix = resolved.unit;
    if (text.endsWith(suffix)) text = text.slice(0, -suffix.length).trim();
  }
  if (text === "" || text === "-" || text === "+" || text === ".") return null;
  if (!/^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/.test(text)) return null;
  const parsed = Number(text);
  if (!Number.isFinite(parsed)) return null;
  const unFactored = resolved.factor === 0 ? parsed : parsed / resolved.factor;
  return clampNumber(unFactored, resolved.min, resolved.max);
}

/**
 * Apply one keyboard/step increment.
 * `accelerate` (Shift) multiplies by 10; `fine` (Alt) divides by 10 —
 * §4.10 of the design report. The result is clamped and rounded to precision.
 */
export function stepNumber(
  value: number,
  direction: 1 | -1,
  spec?: NumberFormatSpec,
  modifiers?: { shift?: boolean; alt?: boolean }
): number {
  const resolved = resolveNumberFormatSpec(spec);
  const multiplier = modifiers?.shift ? 10 : modifiers?.alt ? 0.1 : 1;
  const delta = resolved.step * multiplier * direction;
  return clampNumber(roundToPrecision(value + delta, resolved.precision), resolved.min, resolved.max);
}
