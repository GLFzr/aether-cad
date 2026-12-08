/**
 * AETHER-CAD · import result summarizer (WP-G6)
 * ============================================================================
 * Converts one import endpoint payload into the honest field list the wizard
 * shows. Rules:
 *  - every number shown comes from the response (never re-derived),
 *  - `degraded_reason` is displayed verbatim when the kernel declares a
 *    degradation (Z projection, type-126 curves not converted, bbox hull, ...),
 *  - "skipped / unmatched" counters are listed explicitly instead of being
 *    folded into a success flag,
 *  - a null value is rendered as "—", not as 0.
 * ============================================================================
 */

import type { FeatureTranslator } from "../../lib/featureMessages";
import { formatNumber } from "../../lib/format";
import { formatByteSize } from "../../lib/fileDownload";
import type { ImportDxfResult, ImportIgesResult, ImportStepResult } from "../../api/endpoints";
import type { StatusKind } from "../../design/contracts";
import type { ImportFormat } from "./detect";
import type { ImportMessageKey } from "./messages";

/** Workspace side effect reported by the import (`workspace_effect` / `activated`). */
export type ImportWorkspaceEffect = "none" | "activated" | "importedOnly" | null;

/** One displayed field of the import summary. */
export interface ImportSummaryField {
  readonly key: string;
  readonly labelKey: ImportMessageKey;
  readonly value: string;
}

/** Honest summary of one successful import answer. */
export interface ImportSummary {
  readonly format: ImportFormat;
  /** `live` when the answer is exact, `degraded` when the kernel declared a limitation. */
  readonly status: StatusKind;
  readonly degradedReason: string | null;
  readonly fields: readonly ImportSummaryField[];
  /** Explicitly skipped / not-converted items (never folded into "success"). */
  readonly skipped: readonly string[];
  /** Honesty notes that always accompany the result. */
  readonly notes: readonly ImportMessageKey[];
  readonly workspaceNote: ImportWorkspaceEffect;
  readonly raw: unknown;
}

type ImportTranslator = FeatureTranslator<ImportMessageKey>;

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function numberValue(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function textValue(value: unknown): string | null {
  return typeof value === "string" && value.trim().length > 0 ? value : null;
}

function vector(value: unknown, digits = 2): string {
  if (!Array.isArray(value)) return "—";
  const parts = value.filter((item): item is number => typeof item === "number");
  if (parts.length === 0) return "—";
  return `[${parts.map((part) => formatNumber(part, digits)).join(", ")}]`;
}

function bbox(min: unknown, max: unknown): string {
  return `${vector(min)} … ${vector(max)}`;
}

function countText(value: unknown): string {
  const number = numberValue(value);
  return number === null ? "—" : formatNumber(number, 0);
}

function measureText(value: unknown, unit: string, digits = 2): string {
  const number = numberValue(value);
  return number === null ? "—" : `${formatNumber(number, digits)} ${unit}`;
}

function yesNo(value: unknown, t: ImportTranslator): string {
  if (value === true) return t("import.value.yes");
  if (value === false) return t("import.value.no");
  return t("import.value.none");
}

function countsText(value: unknown): string {
  if (!isRecord(value)) return "—";
  const entries = Object.entries(value)
    .filter((entry): entry is [string, number] => typeof entry[1] === "number")
    .sort((left, right) => left[0].localeCompare(right[0]));
  if (entries.length === 0) return "—";
  return entries.map(([key, count]) => `${key}=${count}`).join(", ");
}

function field(
  key: string,
  labelKey: ImportMessageKey,
  value: string
): ImportSummaryField {
  return { key, labelKey, value };
}

function summarizedStep(result: ImportStepResult, t: ImportTranslator): ImportSummary {
  const degradedReason = textValue(result.degraded_reason);
  const status: StatusKind = result.degraded === true ? "degraded" : "live";
  const edgeCount = numberValue(result.edge_count);
  const fields: ImportSummaryField[] = [
    field("handle", "import.fields.handle", numberValue(result.handle) === null ? "—" : String(result.handle)),
    field(
      "payloadBytes",
      "import.fields.payloadBytes",
      numberValue(result.payload_bytes) === null ? "—" : formatByteSize(result.payload_bytes as number)
    ),
    field("schema", "import.result.schema", textValue(result.schema) ?? "—"),
    field("schemaDeclaration", "import.fields.schemaDeclaration", textValue(result.schema_declaration) ?? "—"),
    field("representation", "import.result.representation", textValue(result.representation) ?? "—"),
    field("accuracy", "import.fields.accuracy", textValue(result.accuracy?.kind) ?? "—"),
    field("volume", "import.fields.volume", measureText(result.volume_mm3, "mm³")),
    field("surfaceArea", "import.fields.surfaceArea", measureText(result.surface_area_mm2, "mm²")),
    field("bbox", "import.fields.bbox", bbox(result.bbox_min_mm, result.bbox_max_mm)),
    field("centroid", "import.fields.centroid", vector(result.centroid_mm)),
    field("watertight", "import.fields.watertight", yesNo(result.is_watertight, t)),
    field("faces", "import.fields.faces", countText(result.face_count)),
    edgeCount !== null
      ? field("edges", "import.fields.edges", countText(edgeCount))
      : field(
          "edges",
          "import.fields.edgesUnavailable",
          textValue(result.edge_count_unavailable_reason) ?? "—"
        ),
    field("activated", "import.fields.activated", yesNo(result.activated, t)),
  ];
  return {
    format: "step",
    status,
    degradedReason,
    fields,
    skipped: [],
    notes: ["import.result.honesty", "import.result.honestyStep"],
    workspaceNote: result.activated === false ? "importedOnly" : "activated",
    raw: result,
  };
}

function summarizedDxf(result: ImportDxfResult, t: ImportTranslator): ImportSummary {
  const degradedReason = textValue(result.degraded_reason);
  const status: StatusKind = result.degraded === true ? "degraded" : "live";
  const skipped: string[] = [];
  const skippedLayers = numberValue(result.skipped_layer_entity_count);
  if (skippedLayers !== null && skippedLayers > 0) {
    skipped.push(`${t("import.result.skipped")} · ${t("import.fields.layerCounts")}: ${skippedLayers}`);
  }
  const nonGeometric = numberValue(result.skipped_non_geometric_count);
  if (nonGeometric !== null && nonGeometric > 0) {
    skipped.push(`${t("import.result.skipped")} · ${t("import.fields.entityCounts")}: ${nonGeometric}`);
  }
  if ((numberValue(result.out_of_plane_entity_count) ?? 0) > 0) {
    skipped.push(`${t("import.fields.outOfPlane")}: ${countText(result.out_of_plane_entity_count)}`);
  }
  if ((numberValue(result.duplicate_segment_count) ?? 0) > 0) {
    skipped.push(`${t("import.fields.duplicateSegments")}: ${countText(result.duplicate_segment_count)}`);
  }
  const fields: ImportSummaryField[] = [
    field("profileCount", "import.fields.profileCount", countText(result.profile_count)),
    field("regionCount", "import.fields.regionCount", countText(result.region_count)),
    field("holeCount", "import.fields.holeCount", countText(result.hole_count)),
    field("area", "import.fields.area", measureText(result.area_mm2, "mm²")),
    field("bbox", "import.fields.bbox", bbox(result.bbox_min_mm, result.bbox_max_mm)),
    field("perimeter", "import.fields.perimeter", measureText(result.perimeter_mm, "mm")),
    field("extrusionProfiles", "import.fields.extrusionProfiles", countText(result.extrusion_profile_count)),
    field("entityCounts", "import.fields.entityCounts", countsText(result.entity_counts)),
    field("layerCounts", "import.fields.layerCounts", countsText(result.layer_counts)),
    field("acadVersion", "import.fields.acadVersion", textValue(result.acad_version) ?? "—"),
    field("sourceUnits", "import.fields.sourceUnits", textValue(result.source_units) ?? "—"),
    field("lengthScale", "import.fields.lengthScale", measureText(result.length_scale_to_mm, "", 4)),
  ];
  return {
    format: "dxf",
    status,
    degradedReason,
    fields,
    skipped,
    notes: ["import.result.honesty", "import.result.honestyProfile"],
    workspaceNote: "none",
    raw: result,
  };
}

function summarizedIges(result: ImportIgesResult, t: ImportTranslator): ImportSummary {
  const degradedReason = textValue(result.degraded_reason);
  const status: StatusKind = result.degraded === true ? "degraded" : "live";
  const skipped: string[] = [];
  const notConverted = numberValue(result.not_converted_curve_count);
  if (notConverted !== null && notConverted > 0) {
    skipped.push(`${t("import.fields.nurbsCount")}: ${notConverted}`);
  }
  const skippedTypes = countsText(result.skipped_entity_type_counts);
  if (skippedTypes !== "—") {
    skipped.push(`${t("import.result.skipped")} · ${skippedTypes}`);
  }
  if ((numberValue(result.open_curve_chain_count) ?? 0) > 0) {
    skipped.push(
      `${t("import.result.unmatched")} · ${t("import.fields.closedLoops")}: ${countText(result.open_curve_chain_count)}`
    );
  }
  const fields: ImportSummaryField[] = [
    field("curveCount", "import.fields.curveCount", countText(result.curve_count)),
    field("lineCount", "import.fields.lineCount", countText(result.line_count)),
    field("arcCount", "import.fields.arcCount", countText(result.arc_count)),
    field("nurbsCount", "import.fields.nurbsCount", countText(result.nurbs_curve_count)),
    field("transformed", "import.fields.transformed", countText(result.transformed_curve_count)),
    field("closedLoops", "import.fields.closedLoops", countText(result.closed_loop_count)),
    field("planarProfile", "import.fields.planarProfile", yesNo(result.planar_profile_available, t)),
    field("area", "import.fields.area", measureText(result.area_mm2, "mm²")),
    field("profileCount", "import.fields.profileCount", countText(result.profile_count)),
    field("bbox", "import.fields.bbox", bbox(result.bbox_min_mm, result.bbox_max_mm)),
    field("bboxControlPolygon", "import.fields.bboxControlPolygon", yesNo(result.bbox_includes_control_polygons, t)),
    field("totalLength", "import.fields.totalLength", measureText(result.total_length_mm, "mm")),
    field("declarationMismatch", "import.fields.declarationMismatch", textValue(result.declaration_mismatch) ?? "—"),
    field("sourceUnits", "import.fields.sourceUnits", textValue(result.source_units) ?? "—"),
  ];
  return {
    format: "iges",
    status,
    degradedReason,
    fields,
    skipped,
    notes: ["import.result.honesty", "import.result.honestyProfile"],
    workspaceNote: "none",
    raw: result,
  };
}

/** Build the honest summary of one import answer. */
export function summarizeImport(
  format: ImportFormat,
  result: ImportStepResult | ImportDxfResult | ImportIgesResult,
  t: ImportTranslator
): ImportSummary {
  switch (format) {
    case "step":
      return summarizedStep(result as ImportStepResult, t);
    case "dxf":
      return summarizedDxf(result as ImportDxfResult, t);
    case "iges":
      return summarizedIges(result as ImportIgesResult, t);
  }
}
