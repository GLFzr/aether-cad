/**
 * AETHER-CAD · Physical-quantity formatting for the inspector (WP-G5)
 * ============================================================================
 * Every geometry / mass number rendered by the property inspector goes through
 * a `NumberFormatSpec` (frozen in `design/contracts.ts`, formatted by
 * `components/primitives/format.ts`). This module only owns the SPECS and the
 * "unknown" policy:
 *
 *   HONESTY RULE (05 §6.2 H11 / plan C12)
 *   An absent, non-finite or semantically-undefined value is NEVER rendered as
 *   0. `formatQuantity` returns `不可用（<reason>）` (localised by the caller)
 *   instead. A zero is only ever rendered when the backend actually reported a
 *   finite zero.
 *
 * Units:
 *   - length / area / volume / mass / density / angle carry their unit,
 *   - directions (normals, tangents) are unit-less component triples,
 *   - the inertia tensor is displayed in kg·m² using scientific notation
 *     because real second moments are ~1e-3…1e-6 and fixed point would print
 *     a row of zeros.
 */
import { formatNumber, type NumberFormatSpec } from "../components/primitives";

/** Millimetres, 2 decimals (`412.70 mm`). */
export const LENGTH_SPEC: NumberFormatSpec = {
  unit: "mm",
  precision: 2,
  spaceBeforeUnit: true,
};

/** Square millimetres, 2 decimals. */
export const AREA_SPEC: NumberFormatSpec = {
  unit: "mm²",
  precision: 2,
  spaceBeforeUnit: true,
};

/** Cubic millimetres, 2 decimals. */
export const VOLUME_MM3_SPEC: NumberFormatSpec = {
  unit: "mm³",
  precision: 2,
  spaceBeforeUnit: true,
};

/** Cubic centimetres (1 cm³ = 1000 mm³), 3 decimals. */
export const VOLUME_CM3_SPEC: NumberFormatSpec = {
  unit: "cm³",
  precision: 3,
  spaceBeforeUnit: true,
};

/** Kilograms, 4 decimals — a 480 cm³ steel part weighs ~3.768 kg. */
export const MASS_KG_SPEC: NumberFormatSpec = {
  unit: "kg",
  precision: 4,
  spaceBeforeUnit: true,
};

/** Kilograms per cubic metre, integer (material densities are 4-digit). */
export const DENSITY_SPEC: NumberFormatSpec = {
  unit: "kg/m³",
  precision: 0,
  spaceBeforeUnit: true,
};

/** Degrees, 2 decimals. */
export const ANGLE_SPEC: NumberFormatSpec = {
  unit: "°",
  precision: 2,
  spaceBeforeUnit: false,
};

/** Dimensionless direction components, 3 decimals, no unit. */
export const DIRECTION_SPEC: NumberFormatSpec = {
  unit: "",
  precision: 3,
  spaceBeforeUnit: false,
};

/** Axis labels used by the vector renderers. */
export const AXIS_LABELS = ["X", "Y", "Z"] as const;

/** Unit of the inertia tensor. */
export const INERTIA_UNIT = "kg·m²";

/** `1 cm³` in `mm³`. */
export const MM3_PER_CM3 = 1000;

/** True only for a real, finite number (never `NaN` / `Infinity`). */
export function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

/** True for a finite 3-component vector. */
export function isFiniteVector(value: unknown): value is readonly [number, number, number] {
  return (
    Array.isArray(value) &&
    value.length === 3 &&
    value.every((component) => isFiniteNumber(component))
  );
}

/** Format a number; `null` for absent / non-finite input (never a fake zero). */
export function formatSpecValue(value: unknown, spec: NumberFormatSpec): string | null {
  if (!isFiniteNumber(value)) return null;
  return formatNumber(value, spec);
}

/**
 * Format a quantity or explain why it is unavailable.
 *
 * @param value          contract value (may be null / non-finite at runtime)
 * @param spec           display spec (unit + precision)
 * @param unavailable    already-localised reason, e.g. "内核未返回该字段"
 */
export function formatQuantity(
  value: unknown,
  spec: NumberFormatSpec,
  unavailable: string
): string {
  return formatSpecValue(value, spec) ?? `不可用（${unavailable}）`;
}

/** Localised "unavailable" wrapper for non-numeric facts. */
export function formatUnavailable(reason: string): string {
  return `不可用（${reason}）`;
}

/** `X 12.40 · Y 3.10 · Z 48.02 mm` — `null` when the vector is absent. */
export function formatAxisVector(
  vector: unknown,
  spec: NumberFormatSpec = LENGTH_SPEC
): string | null {
  if (!Array.isArray(vector) || vector.length !== 3) return null;
  // Components are unit-less; the unit is appended ONCE after the triple.
  const componentSpec: NumberFormatSpec = { ...spec, unit: "", spaceBeforeUnit: false };
  const parts: string[] = [];
  for (let index = 0; index < 3; index += 1) {
    const text = formatSpecValue(vector[index], componentSpec);
    if (text === null) return null;
    parts.push(`${AXIS_LABELS[index]} ${text}`);
  }
  const unit = spec.unit ? ` ${spec.unit}` : "";
  return `${parts.join(" · ")}${unit}`;
}

/** Euclidian norm of a geometric vector; `null` when not a finite triple. */
export function vectorNorm(vector: unknown): number | null {
  if (!isFiniteVector(vector)) return null;
  const [x, y, z] = vector;
  return Math.sqrt(x * x + y * y + z * z);
}

/**
 * True when the backend reported a usable direction.
 *
 * A zero vector is NOT a direction: for curved faces the kernel has no single
 * normal and some bridges fill `[0,0,0]`. Rendering `0.000` would be a lie, so
 * callers render the matching "unavailable" reason instead.
 */
export function hasUsableDirection(vector: unknown): boolean {
  const norm = vectorNorm(vector);
  return norm !== null && norm > 1e-9;
}

/** `1.234e-4` in the inertia unit (`kg·m²`). */
export function formatScientific(value: unknown, digits = 3): string | null {
  if (!isFiniteNumber(value)) return null;
  return value.toExponential(digits);
}

/** Volume rendered as both mm³ and cm³ (`480,000.00 mm³ · 480.000 cm³`). */
export interface VolumeDisplay {
  readonly mm3: string;
  readonly cm3: string;
  readonly combined: string;
}

/** Render a volume in both engineering units. */
export function formatVolumeBoth(volumeMm3: unknown): VolumeDisplay | null {
  const mm3 = formatSpecValue(volumeMm3, VOLUME_MM3_SPEC);
  if (mm3 === null) return null;
  const cm3 = formatSpecValue((volumeMm3 as number) / MM3_PER_CM3, VOLUME_CM3_SPEC);
  return { mm3, cm3: cm3 ?? "—", combined: `${mm3} · ${cm3 ?? "—"}` };
}

/** Bounding-box dimensions from `bbox_min_mm` / `bbox_max_mm`. */
export function formatBboxSize(
  bboxMin: unknown,
  bboxMax: unknown
): string | null {
  if (!isFiniteVector(bboxMin) || !isFiniteVector(bboxMax)) return null;
  const size: [number, number, number] = [
    bboxMax[0] - bboxMin[0],
    bboxMax[1] - bboxMin[1],
    bboxMax[2] - bboxMin[2],
  ];
  if (size.some((component) => !Number.isFinite(component) || component < 0)) return null;
  const componentSpec: NumberFormatSpec = { ...LENGTH_SPEC, unit: "" };
  return `${formatNumber(size[0], componentSpec)} × ${formatNumber(
    size[1],
    componentSpec
  )} × ${formatNumber(size[2], componentSpec)} mm`;
}

/** `(x, y, z) → (x, y, z)` corner pair. */
export function formatBboxCorners(bboxMin: unknown, bboxMax: unknown): string | null {
  const min = formatAxisVector(bboxMin);
  const max = formatAxisVector(bboxMax);
  if (min === null || max === null) return null;
  return `${min}  →  ${max}`;
}
