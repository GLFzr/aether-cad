/**
 * AETHER-CAD · export availability probe (WP-G6)
 * ============================================================================
 * Implements the "never click to discover a refusal" rule from plan §5.1:
 * before any export button is enabled, the panel asks the kernel what the
 * current handle can actually deliver.
 *
 * Two measured sources (05 report §2.3):
 *  1. MCP `aether_export_manufacturing_bundle` — its receipt carries the
 *     measured `schema` / `schema_error`, the per-channel `unavailable` map and
 *     the actual bundle contents (`stp`, `igs`, `stl`, `hlr_svg`, `hlr_dxf`).
 *     STEP/STL are always written; IGES/HLR are refused on OCCT-owned handles.
 *  2. `POST /api/drawing/summary` — the parametric drawing precondition check
 *     (evaluated solid + analytic B-Rep + declared dimension source). A 409 here
 *     is the same refusal the drawing_dxf/drawing_svg exports would hit.
 *
 * The probe never invents availability: a channel with no bytes and no reason is
 * reported as `unknown`, not as "probably fine".
 * ============================================================================
 */

import { isAetherError, normalizeAetherError, type AetherError } from "../../api/errors";
import type { AetherApi, DrawingSummary } from "../../api/endpoints";
import type { McpClient } from "../../api/mcpClient";
import {
  DELIVERY_KINDS,
  idleAvailability,
  type AvailabilityEntry,
  type DeliveryAvailability,
  type ProbeEvidence,
  type ProbeOutcome,
} from "./types";

/** The subset of `aether_export_manufacturing_bundle`'s payload the probe reads. */
export interface ExportBundlePayload {
  readonly part_name?: string;
  readonly ap242?: boolean;
  readonly schema?: string | null;
  readonly schema_error?: string | null;
  readonly schema_source?: string | null;
  readonly solid?: string;
  readonly pmi?: { readonly entity_count?: number; readonly [key: string]: unknown } | null;
  readonly drawing?: {
    readonly available?: boolean;
    readonly reason?: string;
    readonly dimension_count?: number;
    readonly unmatched_seeds?: readonly unknown[];
    readonly skipped_sources?: readonly string[];
    readonly [key: string]: unknown;
  } | null;
  readonly bundle?: Readonly<Record<string, string | null | undefined>>;
  readonly bundle_info?: Readonly<Record<string, number | null>>;
  readonly unavailable?: Readonly<Record<string, string | null | undefined>>;
  readonly [key: string]: unknown;
}

/** Name of the MCP tool that owns the manufacturing bundle. */
export const EXPORT_BUNDLE_TOOL = "aether_export_manufacturing_bundle";

/** Options of one probe round. */
export interface ProbeDeliveryOptions {
  readonly mcp: McpClient;
  readonly api: AetherApi;
  readonly partName: string;
  readonly ap242: boolean;
  /** Mock mode has no kernel channel: nothing can be claimed. */
  readonly mockMode: boolean;
}

/** Why the tool refused the whole bundle (no solid / other kernel refusal). */
function classifyBundleBlocker(reason: string, hint: string | null): ProbeOutcome["blocker"] {
  if (/no evaluated (solid|snapshot)|apply_code_patch|no evaluated/i.test(reason)) {
    return { localReasonKey: "delivery.blocked.noSolid" };
  }
  return { kernelReason: reason, ...(hint ? { hint } : {}) };
}

function unavailableReason(payload: ExportBundlePayload, channel: string): string | null {
  const value = payload.unavailable?.[channel];
  return typeof value === "string" && value.trim().length > 0 ? value : null;
}

/**
 * Availability of one MCP bundle channel, measured from the receipt:
 * bytes present → live; no bytes + kernel reason → refused; neither → unknown.
 */
export function bundleChannelEntry(payload: ExportBundlePayload, channel: string): AvailabilityEntry {
  const bytes = payload.bundle?.[channel];
  const present = typeof bytes === "string" && bytes.length > 0;
  if (present) return { status: "live" };
  const reason = unavailableReason(payload, channel);
  if (reason) return { status: "refused", kernelReason: reason };
  return { status: "unknown", localReasonKey: "delivery.unknown.emptyChannel" };
}

/** Manufacturing availability implied by one supported bundle receipt. */
export function availabilityFromBundle(payload: ExportBundlePayload): DeliveryAvailability {
  const availability = idleAvailability();
  availability.stp = bundleChannelEntry(payload, "stp");
  availability.stl = bundleChannelEntry(payload, "stl");
  availability.igs = bundleChannelEntry(payload, "igs");
  availability.hlr_svg = bundleChannelEntry(payload, "hlr_svg");
  availability.hlr_dxf = bundleChannelEntry(payload, "hlr_dxf");
  return availability;
}

const DRAWING_KINDS = ["drawing_dxf", "drawing_svg", "drawing_summary"] as const;

/** Result of probing the parametric drawing preconditions. */
export interface DrawingProbeResult {
  readonly entries: Readonly<Record<(typeof DRAWING_KINDS)[number], AvailabilityEntry>>;
  readonly summary: DrawingSummary | null;
  readonly error: AetherError | null;
}

/**
 * Probe `POST /api/drawing/summary`.
 *
 * 200 → the drawing channel is available (the summary payload is retained for
 * the receipt). A refusal (409 "no evaluated solid / OCCT-owned / no dimension
 * source") keeps the kernel's reason verbatim. Any other failure is `unknown`.
 */
export async function probeDrawingChannels(
  api: AetherApi,
  partName: string
): Promise<DrawingProbeResult> {
  try {
    const summary = await api.drawingSummary({ partName });
    const entry: AvailabilityEntry = { status: "live" };
    const entries = {
      drawing_dxf: entry,
      drawing_svg: entry,
      drawing_summary: entry,
    } as const;
    return { entries, summary, error: null };
  } catch (thrown) {
    const error = normalizeAetherError(thrown);
    const entry: AvailabilityEntry =
      error.kind === "refused"
        ? {
            status: "refused",
            kernelReason: error.reason ?? error.message,
            ...(error.hint ? { hint: error.hint } : {}),
          }
        : { status: "unknown", kernelReason: error.message };
    const entries = {
      drawing_dxf: entry,
      drawing_svg: entry,
      drawing_summary: entry,
    } as const;
    return { entries, summary: null, error };
  }
}

function setAllWithReason(
  availability: DeliveryAvailability,
  reason: AvailabilityEntry
): DeliveryAvailability {
  const next = { ...availability };
  for (const kind of DELIVERY_KINDS) next[kind] = reason;
  return next;
}

function evidenceFromPayload(
  payload: ExportBundlePayload,
  ap242Requested: boolean
): ProbeEvidence {
  const unavailable: Record<string, string> = {};
  for (const [channel, value] of Object.entries(payload.unavailable ?? {})) {
    if (typeof value === "string" && value.trim().length > 0) unavailable[channel] = value;
  }
  const bundleInfo: Record<string, number | null> = {};
  for (const [key, value] of Object.entries(payload.bundle_info ?? {})) {
    bundleInfo[key] = typeof value === "number" ? value : null;
  }
  return {
    schema: typeof payload.schema === "string" ? payload.schema : null,
    schemaError: typeof payload.schema_error === "string" ? payload.schema_error : null,
    ap242Requested,
    unavailable,
    drawingAvailable: payload.drawing?.available === true,
    drawingReason: typeof payload.drawing?.reason === "string" ? payload.drawing.reason : null,
    bundleInfo,
    probedAt: Date.now(),
    source:
      "MCP aether_export_manufacturing_bundle (receipt) + POST /api/drawing/summary (measured)",
  };
}

/**
 * Probe the whole delivery matrix in one round.
 *
 * Both sources are asked in parallel; one failing source does not hide the
 * other (e.g. a missing solid blocks everything, but the transport error is
 * still reported instead of claiming "unknown everywhere" silently).
 */
export async function probeDelivery(options: ProbeDeliveryOptions): Promise<ProbeOutcome> {
  if (options.mockMode) {
    const availability = setAllWithReason(idleAvailability(), {
      status: "unknown",
      localReasonKey: "delivery.blocked.mock",
    });
    return {
      ok: false,
      availability,
      evidence: null,
      blocker: { localReasonKey: "delivery.blocked.mock" },
      error: null,
    };
  }

  const [bundleSettled, drawingResult] = await Promise.all([
    (async () => {
      try {
        return await options.mcp.callTool<ExportBundlePayload>(EXPORT_BUNDLE_TOOL, {
          part_name: options.partName,
          use_ap242: options.ap242,
        });
      } catch (thrown) {
        return normalizeAetherError(thrown);
      }
    })(),
    probeDrawingChannels(options.api, options.partName),
  ]);

  // The drawing probe is independent and its measured answer stands regardless.
  const availability = idleAvailability();
  let evidence: ProbeEvidence | null = null;
  let blocker: ProbeOutcome["blocker"] = null;
  let transportError: AetherError | null = null;
  let ok = false;

  if (isAetherError(bundleSettled)) {
    transportError = bundleSettled;
    blocker = { localReasonKey: "delivery.blocked.transport" };
    for (const kind of DELIVERY_KINDS) {
      availability[kind] = { status: "unknown", kernelReason: bundleSettled.message };
    }
  } else if (bundleSettled.isError) {
    transportError = bundleSettled.error ?? null;
    blocker = { kernelReason: bundleSettled.error?.message ?? "the MCP call failed" };
    for (const kind of DELIVERY_KINDS) {
      availability[kind] = {
        status: "unknown",
        kernelReason: bundleSettled.error?.message ?? "the MCP call failed",
      };
    }
  } else if (!bundleSettled.supported) {
    const reason = bundleSettled.reason ?? "the kernel refused the manufacturing bundle without a reason";
    const hint = bundleSettled.hint ?? null;
    blocker = classifyBundleBlocker(reason, hint);
    for (const kind of DELIVERY_KINDS) {
      availability[kind] = { status: "unknown", kernelReason: reason, ...(hint ? { hint } : {}) };
    }
  } else if (bundleSettled.payload) {
    const payload = bundleSettled.payload;
    const derived = availabilityFromBundle(payload);
    Object.assign(availability, derived);
    evidence = evidenceFromPayload(payload, options.ap242);
    ok = true;

    // Bundle-declared drawing availability is cross-checked against the direct
    // drawing probe below; it is kept in the evidence either way.
  } else {
    blocker = { kernelReason: "the export tool answered supported:true without a payload" };
    for (const kind of DELIVERY_KINDS) {
      availability[kind] = { status: "unknown", localReasonKey: "delivery.unknown.channel" };
    }
  }

  // Drawing channels: the direct route answer wins (same server preconditions).
  for (const kind of DRAWING_KINDS) {
    availability[kind] = drawingResult.entries[kind];
  }
  if (ok && evidence && evidence.drawingAvailable === false) {
    const bundleReason = evidence.drawingReason ?? "the export bundle reported the drawing channel unavailable";
    for (const kind of DRAWING_KINDS) {
      const direct = drawingResult.entries[kind];
      if (direct.status === "live") {
        // Two endpoints disagree — never silently pick the optimistic one.
        availability[kind] = {
          status: "unknown",
          kernelReason: `drawing probe succeeded but the export bundle reported the drawing channel unavailable: ${bundleReason}`,
        };
      }
    }
  }

  return {
    ok,
    availability,
    evidence,
    blocker,
    error: transportError ?? drawingResult.error,
  };
}
