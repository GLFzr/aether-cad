/**
 * AETHER-CAD · export execution (WP-G6)
 * ============================================================================
 * Runs one deliverable and returns a **measured receipt** — the thing the old
 * UI never had (H5/H6/H15):
 *
 *  - manufacturing formats (STEP / IGES / STL / HLR) execute the MCP tool
 *    `aether_export_manufacturing_bundle`, whose receipt carries the measured
 *    `schema` / `schema_error`, the channel bytes and `bundle_info`. Using the
 *    MCP tool (not `POST /api/export/stp`) is what makes the AP242 switch real:
 *    the HTTP route hardcodes `use_ap242 = true` (`server.rs:289`).
 *  - drawing formats use their dedicated HTTP routes, and the receipt measures
 *    the returned byte count client-side (no schema claim — the format has none).
 *  - a STEP receipt whose requested AP242 is not what the file declares is
 *    flagged `schema-mismatch`; a STEP file without FILE_SCHEMA reports
 *    `schema:null` + `schemaError` instead of any guessed schema.
 * ============================================================================
 */

import {
  AetherError,
  classifyMcpToolResult,
  normalizeAetherError,
  type McpToolOutcome,
} from "../../api/errors";
import type { AetherApi, ExportKind, ExportedFile } from "../../api/endpoints";
import { sanitizePartName } from "../../api/endpoints";
import type { McpClient } from "../../api/mcpClient";
import { saveTextFile, utf8ByteLength } from "../../lib/fileDownload";
import {
  DELIVERY_META,
  type DeliveryKind,
  type ExportReceipt,
} from "./types";
import { EXPORT_BUNDLE_TOOL, type ExportBundlePayload } from "./probe";

/** Inputs shared by every export execution. */
export interface ExecuteExportOptions {
  readonly api: AetherApi;
  readonly mcp: McpClient;
  readonly partName: string;
  readonly ap242: boolean;
}

let receiptCounter = 0;

function nextReceiptId(): string {
  receiptCounter += 1;
  return `export-${Date.now().toString(36)}-${receiptCounter.toString(36)}`;
}

function nowMs(): number {
  if (typeof performance !== "undefined" && typeof performance.now === "function") {
    return performance.now();
  }
  return Date.now();
}

/** True when a measured schema belongs to the AP242 family. */
export function isAp242Schema(schema: string | null): boolean {
  if (!schema) return false;
  return /AP242|MANAGED_MODEL_BASED_3D_ENGINEERING/i.test(schema);
}

function toRefusal(
  outcome: McpToolOutcome,
  tool: string,
  fallbackReason: string
): AetherError {
  if (outcome.refusal) return outcome.refusal;
  return new AetherError({
    kind: "refused",
    message: `${tool} refused the export: ${outcome.reason ?? fallbackReason}`,
    reason: outcome.reason ?? fallbackReason,
    hint: outcome.hint,
    source: "mcp",
    retryable: false,
    userMessageKey: "status.refused",
  });
}

function bundleUnavailableReason(payload: ExportBundlePayload, channel: string): string | null {
  const value = payload.unavailable?.[channel];
  return typeof value === "string" && value.trim().length > 0 ? value : null;
}

/**
 * Execute one deliverable.
 *
 * Throws {@link AetherError}:
 *  - `refused` for `supported:false` / an empty channel with the kernel reason,
 *  - transport/http/jsonrpc for real failures.
 * A returned receipt means the kernel really produced bytes.
 */
export async function executeDeliveryExport(
  kind: DeliveryKind,
  options: ExecuteExportOptions
): Promise<ExportReceipt> {
  const started = nowMs();
  const meta = DELIVERY_META[kind];
  const partName = sanitizePartName(options.partName);
  const filename = `${partName}${meta.filenameSuffix}`;

  if (meta.source === "mcp-bundle") {
    const result = await options.mcp.callTool<ExportBundlePayload>(EXPORT_BUNDLE_TOOL, {
      part_name: partName,
      use_ap242: options.ap242,
    });
    if (result.isError) {
      throw result.error ?? new AetherError({
        kind: "jsonrpc",
        message: `${EXPORT_BUNDLE_TOOL} failed without a normalized error`,
        source: "mcp",
        userMessageKey: "error.unknown",
      });
    }
    if (!result.supported) {
      throw toRefusal(
        classifyMcpToolResult(result.raw, EXPORT_BUNDLE_TOOL),
        EXPORT_BUNDLE_TOOL,
        "the kernel cannot export the current solid"
      );
    }
    const payload = result.payload ?? {};
    const content = payload.bundle?.[meta.channel];
    if (typeof content !== "string" || content.length === 0) {
      const kernelReason = bundleUnavailableReason(payload, meta.channel);
      throw new AetherError({
        kind: "refused",
        message: kernelReason
          ? `${EXPORT_BUNDLE_TOOL} reported channel '${meta.channel}' unavailable: ${kernelReason}`
          : `${EXPORT_BUNDLE_TOOL} returned no bytes for channel '${meta.channel}' without a reason`,
        reason:
          kernelReason ??
          `the kernel produced no bytes for the '${meta.channel}' export channel and gave no reason`,
        source: "mcp",
        retryable: false,
        userMessageKey: "status.refused",
        payload,
      });
    }

    const schema = typeof payload.schema === "string" ? payload.schema : null;
    const schemaError = typeof payload.schema_error === "string" ? payload.schema_error : null;
    const requestedAp242 = kind === "stp" ? options.ap242 : null;
    const warning =
      kind === "stp" && options.ap242 && schema !== null && !isAp242Schema(schema)
        ? ("schema-mismatch" as const)
        : null;
    const pmiEntityCount =
      typeof payload.pmi?.entity_count === "number" ? payload.pmi.entity_count : null;
    const downloaded = saveTextFile(filename, content, meta.contentType);

    return {
      id: nextReceiptId(),
      kind,
      filename,
      bytes: utf8ByteLength(content),
      schema,
      schemaError,
      channel: meta.channel,
      contentType: meta.contentType,
      durationMs: nowMs() - started,
      requestedAp242,
      partName,
      source: "mcp",
      measuredAt: Date.now(),
      warning,
      pmiEntityCount,
      downloaded,
      content,
    };
  }

  if (meta.source === "http-drawing") {
    const summary = await options.api.drawingSummary({ partName });
    const content = JSON.stringify(summary, null, 2);
    const downloaded = saveTextFile(filename, content, meta.contentType);
    return {
      id: nextReceiptId(),
      kind,
      filename,
      bytes: utf8ByteLength(content),
      schema: null,
      schemaError: null,
      channel: meta.channel,
      contentType: meta.contentType,
      durationMs: nowMs() - started,
      requestedAp242: null,
      partName,
      source: "http",
      measuredAt: Date.now(),
      warning: null,
      pmiEntityCount: null,
      downloaded,
      content,
    };
  }

  // drawing_dxf / drawing_svg: dedicated HTTP routes (`server.rs:925-957`).
  const file: ExportedFile = await options.api.exportKind(kind as ExportKind, {
    partName,
  });
  return {
    id: nextReceiptId(),
    kind,
    filename,
    bytes: file.bytes,
    schema: file.schema,
    schemaError: file.schemaError,
    channel: file.channel,
    contentType: file.contentType,
    durationMs: nowMs() - started,
    requestedAp242: null,
    partName: file.partName,
    source: "http",
    measuredAt: Date.now(),
    warning: null,
    pmiEntityCount: null,
    downloaded: saveTextFile(filename, file.content, file.contentType),
    content: file.content,
  };
}

/** Normalize an export failure for callers that only need the error object. */
export function asExportError(thrown: unknown): AetherError {
  return normalizeAetherError(thrown);
}
