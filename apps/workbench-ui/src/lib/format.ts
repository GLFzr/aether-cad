import type { PhysicalUnit } from "../types/contracts";

/**
 * Unit conversion and display helpers shared by the workbench panels and the
 * 3D viewport overlay. All geometry stored in AETHER-CAD contracts is in
 * millimetres / mm² / mm³, so every formatter takes an SI value and converts it
 * to the unit requested by the parameter contract.
 */

/** Millimetres in one unit of the given length unit. */
const MM_PER_UNIT: Partial<Record<PhysicalUnit, number>> = {
  Millimeter: 1,
  Centimeter: 10,
  Meter: 1000,
  Inch: 25.4,
};

const UNIT_SUFFIX: Record<PhysicalUnit, string> = {
  Millimeter: "mm",
  Centimeter: "cm",
  Meter: "m",
  Inch: "in",
  Degree: "°",
  Radian: "rad",
  Newton: "N",
  MegaPascal: "MPa",
  Dimensionless: "",
};

const NUMBER_FORMATTER = new Map<string, Intl.NumberFormat>();

function formatterFor(fractionDigits: number): Intl.NumberFormat {
  const key = String(fractionDigits);
  let formatter = NUMBER_FORMATTER.get(key);
  if (!formatter) {
    formatter = new Intl.NumberFormat("en-US", {
      minimumFractionDigits: fractionDigits,
      maximumFractionDigits: fractionDigits,
    });
    NUMBER_FORMATTER.set(key, formatter);
  }
  return formatter;
}

/** Display suffix for a physical unit ("" for dimensionless values). */
export function unitSuffix(unit: PhysicalUnit): string {
  return UNIT_SUFFIX[unit] ?? "";
}

/** True when the unit is a length expressed in mm-convertible units. */
export function isLengthUnit(unit: PhysicalUnit): boolean {
  return MM_PER_UNIT[unit] !== undefined;
}

/** Convert a millimetre value into `unit` (angles and other units pass through). */
export function fromMillimeters(valueMm: number, unit: PhysicalUnit): number {
  const factor = MM_PER_UNIT[unit];
  return factor === undefined ? valueMm : valueMm / factor;
}

/** Convert a value expressed in `unit` back into millimetres. */
export function toMillimeters(value: number, unit: PhysicalUnit): number {
  const factor = MM_PER_UNIT[unit];
  return factor === undefined ? value : value * factor;
}

/** Locale-independent number formatting with a fixed number of decimals. */
export function formatNumber(value: number, fractionDigits = 2): string {
  if (!Number.isFinite(value)) return "—";
  const safeDigits = Math.max(0, Math.min(6, Math.trunc(fractionDigits)));
  return formatterFor(safeDigits).format(value);
}

/** Format an mm-based dimension in the requested unit, e.g. `120.00 mm`. */
export function formatDimension(
  valueMm: number,
  unit: PhysicalUnit = "Millimeter",
  fractionDigits = 2
): string {
  const converted = fromMillimeters(valueMm, unit);
  const text = formatNumber(converted, fractionDigits);
  const suffix = unitSuffix(unit);
  if (!suffix) return text;
  // Angular units read better without a space, linear units with one.
  return unit === "Degree" || unit === "Radian" ? `${text}${suffix}` : `${text} ${suffix}`;
}

/** Length shorthand used by the viewport HUD (defaults to one decimal). */
export function formatLengthMm(valueMm: number, fractionDigits = 1): string {
  return formatDimension(valueMm, "Millimeter", fractionDigits);
}

/**
 * Format a PMI tolerance pair (values in mm).
 * Symmetric tolerances collapse to `±0.021`; asymmetric ones use `+0.050 / -0.010`.
 */
export function formatTolerance(
  upper?: number | null,
  lower?: number | null,
  fractionDigits = 3
): string {
  const hasUpper = typeof upper === "number" && Number.isFinite(upper);
  const hasLower = typeof lower === "number" && Number.isFinite(lower);
  if (!hasUpper && !hasLower) return "";
  if (hasUpper && hasLower) {
    const upperValue = upper as number;
    const lowerValue = lower as number;
    if (upperValue > 0 && Math.abs(upperValue + lowerValue) <= 1e-9) {
      return `±${formatNumber(upperValue, fractionDigits)}`;
    }
    const upperText = `${upperValue < 0 ? "-" : "+"}${formatNumber(Math.abs(upperValue), fractionDigits)}`;
    const lowerText = `${lowerValue < 0 ? "-" : "+"}${formatNumber(Math.abs(lowerValue), fractionDigits)}`;
    return `${upperText} / ${lowerText}`;
  }
  if (hasUpper) {
    return `+${formatNumber(upper as number, fractionDigits)} / -0`;
  }
  return `+0 / ${formatNumber(lower as number, fractionDigits)}`;
}

/** Format a volume in mm³ (thousands-grouped). */
export function formatVolume(volumeMm3: number, fractionDigits = 0): string {
  return `${formatNumber(volumeMm3, fractionDigits)} mm³`;
}

/** Format a signed volume delta such as `+1,204 mm³` / `-240 mm³`. */
export function formatVolumeDelta(deltaMm3: number, fractionDigits = 0): string {
  if (!Number.isFinite(deltaMm3)) return "—";
  const sign = deltaMm3 > 0 ? "+" : deltaMm3 < 0 ? "-" : "";
  return `${sign}${formatNumber(Math.abs(deltaMm3), fractionDigits)} mm³`;
}

/** Format an area in mm². */
export function formatArea(areaMm2: number, fractionDigits = 1): string {
  return `${formatNumber(areaMm2, fractionDigits)} mm²`;
}

/** Format a 0..1 ratio as a percentage. */
export function formatPercent(ratio: number, fractionDigits = 0): string {
  if (!Number.isFinite(ratio)) return "—";
  return `${formatNumber(ratio * 100, fractionDigits)}%`;
}

/** Clamp a value into an inclusive range. */
export function clamp(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return Math.max(min, Math.min(max, value));
}

/** Snap a value to the nearest multiple of `step` (no-op for non-positive steps). */
export function quantize(value: number, step: number): number {
  if (!Number.isFinite(value)) return 0;
  if (!Number.isFinite(step) || step <= 0) return value;
  return Math.round(value / step) * step;
}
