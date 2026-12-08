/**
 * AETHER-CAD · delivery types (WP-G6)
 * ============================================================================
 * Honest availability model for the export centre.
 *
 * The kernel's export channels split by **handle ownership** (05 report §2.3):
 * STEP/STL are always written; IGES / HLR / drawing channels require the
 * analytic B-Rep and answer 501 / `supported:false` for OCCT-owned handles.
 * The panel therefore never "optimistically enables" a format: every button's
 * state comes from a measured probe (`features/delivery/probe.ts`), and a
 * refusal keeps the kernel's own reason.
 * ============================================================================
 */

import type { StatusKind } from "../../design/contracts";
import type { AetherError } from "../../api/errors";
import type { DeliveryMessageKey } from "./messages";

/** The eight deliverables the export centre offers (plan §5 G6). */
export type DeliveryKind =
  | "stp"
  | "igs"
  | "stl"
  | "drawing_dxf"
  | "drawing_svg"
  | "hlr_svg"
  | "hlr_dxf"
  | "drawing_summary";

/** Display/order of the deliverables. */
export const DELIVERY_KINDS: readonly DeliveryKind[] = [
  "stp",
  "igs",
  "stl",
  "drawing_dxf",
  "hlr_svg",
  "hlr_dxf",
  "drawing_svg",
  "drawing_summary",
] as const;

/** Where the bytes come from. */
export type DeliverySource = "mcp-bundle" | "http-export" | "http-drawing";

/** Static metadata of one deliverable (channel/path knowledge only). */
export interface DeliveryKindMeta {
  readonly source: DeliverySource;
  /** Bundle channel (`aether_export_manufacturing_bundle`) or HTTP path. */
  readonly channel: string;
  readonly filenameSuffix: string;
  readonly contentType: string;
}

/** kind → measured channel / filename / content type. */
export const DELIVERY_META: Readonly<Record<DeliveryKind, DeliveryKindMeta>> = {
  stp: { source: "mcp-bundle", channel: "stp", filenameSuffix: ".stp", contentType: "text/plain" },
  igs: { source: "mcp-bundle", channel: "igs", filenameSuffix: ".igs", contentType: "text/plain" },
  stl: { source: "mcp-bundle", channel: "stl", filenameSuffix: ".stl", contentType: "text/plain" },
  drawing_dxf: {
    source: "http-export",
    channel: "drawing_dxf",
    filenameSuffix: "_drawing.dxf",
    contentType: "text/plain",
  },
  drawing_svg: {
    source: "http-export",
    channel: "drawing_dxf",
    filenameSuffix: "_drawing.svg",
    contentType: "image/svg+xml",
  },
  hlr_svg: {
    source: "mcp-bundle",
    channel: "hlr_svg",
    filenameSuffix: "_hlr.svg",
    contentType: "image/svg+xml",
  },
  hlr_dxf: {
    source: "mcp-bundle",
    channel: "hlr_dxf",
    filenameSuffix: "_hlr.dxf",
    contentType: "text/plain",
  },
  drawing_summary: {
    source: "http-drawing",
    channel: "drawing/summary",
    filenameSuffix: "_drawing_summary.json",
    contentType: "application/json",
  },
};

/** One availability answer for a deliverable. */
export interface AvailabilityEntry {
  /** Four-state honesty status. `unknown` = not settled / not probed. */
  readonly status: StatusKind;
  /** The kernel's own reason, displayed verbatim (never paraphrased). */
  readonly kernelReason?: string;
  /** The kernel's actionable hint, when it provided one. */
  readonly hint?: string;
  /** Localized reason used when the blocker is the UI state (mock/no solid). */
  readonly localReasonKey?: DeliveryMessageKey;
}

/** All eight deliverables. */
export type DeliveryAvailability = Record<DeliveryKind, AvailabilityEntry>;

/** A fresh "nothing known yet" matrix. */
export function idleAvailability(): DeliveryAvailability {
  const availability = {} as Record<DeliveryKind, AvailabilityEntry>;
  for (const kind of DELIVERY_KINDS) availability[kind] = { status: "unknown" };
  return availability;
}

/** Measured evidence of one probe round (shown in the panel). */
export interface ProbeEvidence {
  /** Measured schema of the exported STEP bytes (from the tool receipt). */
  readonly schema: string | null;
  /** Why the schema could not be read, or null when it was measured. */
  readonly schemaError: string | null;
  /** `use_ap242` this probe requested (the receipt's `ap242` field is the request). */
  readonly ap242Requested: boolean;
  /** Channel → kernel reason of every channel the tool reported unavailable. */
  readonly unavailable: Readonly<Record<string, string>>;
  /** Whether the parametric drawing channel reported itself available. */
  readonly drawingAvailable: boolean;
  readonly drawingReason: string | null;
  /** Size/topology counters reported by the tool (`bundle_info`). */
  readonly bundleInfo: Readonly<Record<string, number | null>>;
  readonly probedAt: number;
  /** Where the evidence came from (always the real MCP tool + drawing route). */
  readonly source: string;
}

/** Global blocker of the whole export centre (no solid / mock / transport). */
export interface ProbeBlocker {
  readonly localReasonKey?: DeliveryMessageKey;
  readonly kernelReason?: string;
  readonly hint?: string;
}

/** Result of one probe round. */
export interface ProbeOutcome {
  /** True when the manufacturing bundle tool answered with a supported result. */
  readonly ok: boolean;
  readonly availability: DeliveryAvailability;
  readonly evidence: ProbeEvidence | null;
  readonly blocker: ProbeBlocker | null;
  /** Transport/JSON-RPC failure, when the probe itself failed. */
  readonly error: AetherError | null;
}

/** One measured export receipt (shown after every export). */
export interface ExportReceipt {
  readonly id: string;
  readonly kind: DeliveryKind;
  readonly filename: string;
  /** Byte length of the returned payload (UTF-8), measured from the content. */
  readonly bytes: number;
  /** Measured STEP FILE_SCHEMA; null for formats without a schema concept. */
  readonly schema: string | null;
  readonly schemaError: string | null;
  readonly channel: string;
  readonly contentType: string;
  readonly durationMs: number;
  /** `use_ap242` that was really requested, or null for HTTP drawing routes. */
  readonly requestedAp242: boolean | null;
  readonly partName: string;
  readonly source: "mcp" | "http";
  readonly measuredAt: number;
  /** `schema-mismatch` = requested AP242 but the file declares something else. */
  readonly warning: "schema-mismatch" | null;
  /** PMI entity count the tool reported (`pmi.entity_count`), when available. */
  readonly pmiEntityCount: number | null;
  /** Whether the browser download was initiated. */
  readonly downloaded: boolean;
  /** The payload (retained so the diagnostics can quote a truncated excerpt). */
  readonly content: string;
}
