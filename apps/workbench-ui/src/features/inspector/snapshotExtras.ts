/**
 * AETHER-CAD · Snapshot extras reader (WP-G5)
 * ============================================================================
 * The Rust `ConstructiveStepSnapshot` carries the WP-D1 mass-property channel
 * (`density_kg_m3` / `mass_kg` / inertia / `density_source` / accuracy /
 * `mass_property_note` — `crates/aether-contracts/src/lib.rs:605-668`), but the
 * TypeScript mirror in `types/contracts.ts` predates that channel and does not
 * declare those keys.
 *
 * This module is a DEFENSIVE reader for exactly those contract fields:
 *  - it reads the real payload keys, no derivation, no unit reinterpretation,
 *    no "default 7850" fallback in the reader,
 *  - every absent / malformed field becomes `null` together with the backend's
 *    own `mass_property_note` reason where available,
 *  - it never fabricates a zero: `null` means unknown (05 §6.2 H11).
 *
 * Integration note (WP-G5 REPORT §9): when `types/contracts.ts` is extended
 * with the WP-D1 fields, this reader can be replaced by the type directly; the
 * field names/units are the Rust contract's, not invented here.
 */
import type { ConstructiveStepSnapshot } from "../../types/contracts";

/** Where the density behind a mass computation came from (Rust enum). */
export type MaterialDensitySource = "Assigned" | "AssumedDefault";

/** How the mass numbers were obtained (Rust enum). */
export type MassPropertyAccuracy = "AnalyticVolumeOnly" | "BrepIntegration";

/** Row-major symmetric 3×3 second moment about the world origin, in kg·m². */
export type InertiaTensorKgM2 = [
  readonly [number, number, number],
  readonly [number, number, number],
  readonly [number, number, number],
];

/** The optional WP-D1 mass-property slice of a snapshot, defensively read. */
export interface SnapshotMassFields {
  readonly densityKgM3: number | null;
  readonly massKg: number | null;
  readonly inertiaTensor: InertiaTensorKgM2 | null;
  readonly inertiaComponents: readonly number[] | null;
  readonly accuracy: MassPropertyAccuracy | string | null;
  readonly note: string | null;
  readonly inertiaUnavailableReason: string | null;
  readonly densitySource: MaterialDensitySource | string | null;
}

function asRecord(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

function readFiniteNumber(record: Record<string, unknown>, key: string): number | null {
  const value = record[key];
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function readString(record: Record<string, unknown>, key: string): string | null {
  const value = record[key];
  return typeof value === "string" && value.length > 0 ? value : null;
}

function readNumberArray(record: Record<string, unknown>, key: string): readonly number[] | null {
  const value = record[key];
  if (!Array.isArray(value)) return null;
  if (!value.every((entry) => typeof entry === "number" && Number.isFinite(entry))) return null;
  return value as number[];
}

function readInertiaTensor(
  record: Record<string, unknown>,
  key: string
): InertiaTensorKgM2 | null {
  const value = record[key];
  if (!Array.isArray(value) || value.length !== 3) return null;
  const rows: number[][] = [];
  for (const row of value) {
    if (
      !Array.isArray(row) ||
      row.length !== 3 ||
      !row.every((entry) => typeof entry === "number" && Number.isFinite(entry))
    ) {
      return null;
    }
    rows.push(row as number[]);
  }
  return [
    [rows[0]![0]!, rows[0]![1]!, rows[0]![2]!],
    [rows[1]![0]!, rows[1]![1]!, rows[1]![2]!],
    [rows[2]![0]!, rows[2]![1]!, rows[2]![2]!],
  ];
}

/**
 * Read the WP-D1 mass-property fields out of a snapshot.
 * `null` for any field the payload does not carry — never a placeholder value.
 */
export function readSnapshotMassFields(
  snapshot: ConstructiveStepSnapshot | null | undefined
): SnapshotMassFields {
  const record = asRecord(snapshot);
  if (!record) {
    return {
      densityKgM3: null,
      massKg: null,
      inertiaTensor: null,
      inertiaComponents: null,
      accuracy: null,
      note: null,
      inertiaUnavailableReason: null,
      densitySource: null,
    };
  }

  // The standalone MassPropertiesContract names the reason
  // `inertia_unavailable_reason`; the snapshot names it `mass_property_note`.
  // Read both so the panel works for either payload shape.
  const inertiaUnavailableReason =
    readString(record, "inertia_unavailable_reason") ?? readString(record, "mass_property_note");
  const note = readString(record, "mass_property_note");

  return {
    densityKgM3: readFiniteNumber(record, "density_kg_m3"),
    massKg: readFiniteNumber(record, "mass_kg"),
    inertiaTensor: readInertiaTensor(record, "inertia_world_origin_kg_m2"),
    inertiaComponents: readNumberArray(record, "inertia_components_kg_m2"),
    accuracy: readString(record, "mass_property_accuracy"),
    note,
    inertiaUnavailableReason,
    densitySource: readString(record, "density_source"),
  };
}

/** True when the snapshot carries no WP-D1 mass channel at all. */
export function hasNoMassChannel(fields: SnapshotMassFields): boolean {
  return (
    fields.densityKgM3 === null &&
    fields.massKg === null &&
    fields.inertiaTensor === null &&
    fields.accuracy === null &&
    fields.note === null &&
    fields.densitySource === null
  );
}
