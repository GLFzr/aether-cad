/**
 * AETHER-CAD · typed HTTP endpoints (WP-G6)
 * ============================================================================
 * Typed functions for the kernel's complete HTTP surface — the 14 API routes of
 * `crates/aether-app/src/server.rs` (05 report §2.2):
 *
 *   GET  /api/health
 *   POST /api/evaluate
 *   GET  /api/anchors, POST /api/anchors, DELETE /api/anchors/{id}
 *   GET  /api/snapshot/{i}/binary
 *   POST /api/export/{kind}          (10 kinds)
 *   POST /api/scan
 *   POST /api/drawing/summary
 *   POST /api/import/stp|step, /api/import/dxf, /api/import/igs|iges
 *   POST /api/mcp                    (JSON-RPC; the normalized client lives in
 *                                     mcpClient.ts — this one exposes the raw
 *                                     envelope for completeness)
 *
 * Why not reuse `backendClient.ts`: its `exportManufacturing()` returns
 * `{filename, contentType, content}` and drops the two things G-7 requires —
 * the **measured schema** and the **byte length** — and it does not cover six of
 * the routes. `backendClient.ts` is intentionally left untouched (frozen), and
 * this module is additive.
 *
 * Export receipts (`ExportedFile`) are honest:
 *  - `schema` is read back from the returned STEP text's own `FILE_SCHEMA`;
 *    a STEP file without a declaration yields `schema:null` + `schemaError`
 *    (never a guessed `AP242`),
 *  - `bytes` is the byte length of the bytes the server actually returned,
 *  - `channel` names the bundle channel the route is wired to (`server.rs:261-268`).
 * ============================================================================
 */

import { BACKEND_URL } from "../config/runtime";
import type { ConstructiveStepSnapshot, SpatialAnchorContract, UiParameterContract } from "../types/contracts";
import { decodeMeshPacket, type DecodedMeshPacket, type FetchLike } from "./backendClient";
import {
  AetherError,
  fetchGuarded,
  parseJsonResponse,
  reportAetherError,
  safeResponseText,
  toHttpAetherError,
  type AetherRequestContext,
} from "./errors";

/* ==========================================================================
 * Constants: the export kind → bundle channel table
 * ========================================================================== */

/** The 10 export kinds accepted by `POST /api/export/:kind`. */
export type ExportKind =
  | "stp"
  | "step"
  | "igs"
  | "iges"
  | "dxf"
  | "hlr_dxf"
  | "hlr_svg"
  | "stl"
  | "drawing_dxf"
  | "drawing_svg";

/** Every export kind in route-table order. */
export const EXPORT_KINDS: readonly ExportKind[] = [
  "stp",
  "step",
  "igs",
  "iges",
  "dxf",
  "hlr_dxf",
  "hlr_svg",
  "stl",
  "drawing_dxf",
  "drawing_svg",
] as const;

/** One row of the export route table (`server.rs:261-268`, `256-258`). */
export interface ExportKindMeta {
  /** Bundle channel the route reads (`drawing_*` have dedicated handlers). */
  readonly channel: string;
  /** Filename suffix appended to the sanitized part name. */
  readonly filenameSuffix: string;
  /** Response content type the kernel sends (fallback if no header). */
  readonly contentType: string;
  /** Whether this kind is served by the parametric drawing route. */
  readonly drawingRoute: boolean;
}

/** Route table: kind → channel / suffix / content type. */
export const EXPORT_META: Readonly<Record<ExportKind, ExportKindMeta>> = {
  stp: { channel: "stp", filenameSuffix: ".stp", contentType: "text/plain", drawingRoute: false },
  step: { channel: "stp", filenameSuffix: ".stp", contentType: "text/plain", drawingRoute: false },
  igs: { channel: "igs", filenameSuffix: ".igs", contentType: "text/plain", drawingRoute: false },
  iges: { channel: "igs", filenameSuffix: ".igs", contentType: "text/plain", drawingRoute: false },
  dxf: {
    channel: "sheetmetal_dxf",
    filenameSuffix: "_flat.dxf",
    contentType: "text/plain",
    drawingRoute: false,
  },
  hlr_dxf: { channel: "hlr_dxf", filenameSuffix: "_hlr.dxf", contentType: "text/plain", drawingRoute: false },
  hlr_svg: {
    channel: "hlr_svg",
    filenameSuffix: "_hlr.svg",
    contentType: "image/svg+xml",
    drawingRoute: false,
  },
  stl: { channel: "stl", filenameSuffix: ".stl", contentType: "text/plain", drawingRoute: false },
  drawing_dxf: {
    channel: "drawing_dxf",
    filenameSuffix: "_drawing.dxf",
    contentType: "text/plain",
    drawingRoute: true,
  },
  drawing_svg: {
    channel: "drawing_dxf",
    filenameSuffix: "_drawing.svg",
    contentType: "image/svg+xml",
    drawingRoute: true,
  },
};

/** Request options of the parametric drawing routes (`server.rs:853-916`). */
export interface DrawingRequestOptions {
  readonly partName?: string;
  readonly material?: string;
  readonly date?: string;
  readonly drawingNumber?: string;
  readonly revision?: string;
  readonly sectionAxis?: 0 | 1 | 2;
  readonly sectionOffsetMm?: number;
  readonly includeIso?: boolean;
}

/* ==========================================================================
 * Wire response types (snake_case mirrors the server payloads verbatim)
 * ========================================================================== */

/** `GET /api/health`. Deliberately carries no version / backend-type claim. */
export interface HealthResponse {
  readonly status: string;
  readonly kernel: string;
}

/** `POST /api/evaluate` request. */
export interface EvaluateRequest {
  readonly sourceCode: string;
  readonly includeMesh?: boolean;
}

/** `POST /api/evaluate` response (successful evaluation only). */
export interface EvaluateResponse {
  readonly snapshots: ConstructiveStepSnapshot[];
  readonly parameters: UiParameterContract[];
  readonly evaluation?: unknown;
  readonly mesh_included?: boolean;
  readonly mesh_omitted_reason?: string | null;
  readonly mesh_hint?: string | null;
  readonly response_budget_exceeded?: boolean;
}

/** `GET /api/anchors`. */
export interface SpatialAnchorsResponse {
  readonly anchors: SpatialAnchorContract[];
  readonly count: number;
}

/** `POST /api/anchors`. */
export interface CreateSpatialAnchorResponse {
  readonly anchor: SpatialAnchorContract;
  readonly count: number;
}

/** `DELETE /api/anchors/{id}`. */
export interface DeleteSpatialAnchorResponse {
  readonly deleted: string;
  readonly count: number;
}

/** One export receipt: what the server actually returned, measured. */
export interface ExportedFile {
  readonly kind: ExportKind;
  readonly filename: string;
  /** MIME type from the response header (or the route table fallback). */
  readonly contentType: string;
  /** The returned text/SVG bytes decoded as UTF-8 (the download payload). */
  readonly content: string;
  /** Byte length of the returned payload (UTF-8 encoded), not a filename guess. */
  readonly bytes: number;
  /** Bundle channel the route is wired to (`server.rs:261-268`). */
  readonly channel: string;
  /** Measured STEP `FILE_SCHEMA`; null for non-STEP kinds or missing declaration. */
  readonly schema: string | null;
  /** Why `schema` could not be measured (STEP only); never a guess is substituted. */
  readonly schemaError: string | null;
  /** Where `schema` came from; null when the format has no schema concept. */
  readonly schemaSource: string | null;
  /** Honest note about what the HTTP route can/cannot honour. */
  readonly routeNote: string | null;
  readonly durationMs: number;
  readonly partName: string;
}

/** One dimension of `/api/drawing/summary` (04 §2.2 entry 9). */
export interface DrawingDimensionSummary {
  readonly label?: string;
  readonly kind?: string;
  readonly view?: string;
  readonly value_mm?: number | null;
  readonly measured_value_mm?: number | null;
  readonly residual_mm?: number | null;
  readonly source?: string;
}

/** `POST /api/drawing/summary` payload (only the documented fields). */
export interface DrawingSummary {
  readonly supported?: boolean;
  readonly part_name?: string;
  readonly material?: string;
  readonly date?: string;
  readonly drawing_number?: string;
  readonly revision?: string;
  readonly scale_denominator?: number;
  readonly view_count?: number;
  readonly section_present?: boolean;
  readonly section_offset_mm?: number | null;
  readonly dimension_count?: number;
  readonly dimensions?: readonly DrawingDimensionSummary[];
  readonly unmatched_seeds?: readonly unknown[];
  readonly match_tolerance_mm?: number;
  readonly skipped_sources?: readonly string[];
  readonly [key: string]: unknown;
}

/** `POST /api/scan` request (`aether_parameter_sweep` arguments). */
export interface ScanRequest {
  readonly source_code?: string;
  readonly table?: unknown;
  readonly ranges?: unknown;
  readonly density_kg_m3?: number | null;
  readonly max_configs?: number;
}

/** One configuration row of a parameter sweep. */
export interface ScanConfigRow {
  readonly index?: number;
  readonly params?: Readonly<Record<string, number>>;
  readonly ok?: boolean;
  readonly volume_mm3?: number | null;
  readonly [key: string]: unknown;
}

/** `POST /api/scan` response. */
export interface ScanResponse {
  readonly config_count?: number;
  readonly ok_count?: number;
  readonly error_count?: number;
  readonly evaluated_ok_count?: number;
  readonly distinct_volume_count?: number;
  readonly mesh_included?: false;
  readonly configs?: readonly ScanConfigRow[];
  readonly error?: string;
  readonly hint?: string;
  readonly [key: string]: unknown;
}

/** Representation-honesty block of a STEP import (contract D17). */
export interface RepresentationAccuracy {
  readonly kind?: string;
  readonly note?: string;
  readonly [key: string]: unknown;
}

/** `POST /api/import/stp|step` success payload (`tools.rs:1573-1600`). */
export interface ImportStepResult {
  readonly tool?: string;
  readonly supported?: boolean;
  readonly status?: string;
  readonly source?: string;
  readonly handle?: number;
  readonly payload_origin?: string;
  readonly payload_bytes?: number;
  readonly representation?: string;
  readonly degraded?: boolean;
  readonly degraded_reason?: string | null;
  readonly accuracy?: RepresentationAccuracy;
  /** Measured schema the file declares (never echoed from a request). */
  readonly schema?: string;
  readonly schema_declaration?: string | null;
  readonly volume_mm3?: number;
  readonly surface_area_mm2?: number;
  readonly centroid_mm?: readonly number[];
  readonly bbox_min_mm?: readonly number[];
  readonly bbox_max_mm?: readonly number[];
  readonly is_watertight?: boolean;
  readonly face_count?: number;
  readonly edge_count?: number | null;
  readonly edge_count_unavailable_reason?: string | null;
  readonly activated?: boolean;
  readonly [key: string]: unknown;
}

/** `POST /api/import/dxf` success payload (`tools.rs:1846-1897`). */
export interface ImportDxfResult {
  readonly tool?: string;
  readonly supported?: boolean;
  readonly status?: string;
  readonly source?: string;
  readonly format?: string;
  readonly payload_bytes?: number;
  readonly profile_representation?: string;
  readonly degraded?: boolean;
  readonly degraded_reason?: string | null;
  readonly accuracy?: RepresentationAccuracy;
  readonly profile_count?: number;
  readonly region_count?: number;
  readonly hole_count?: number;
  readonly area_mm2?: number;
  readonly bbox_min_mm?: readonly number[];
  readonly bbox_max_mm?: readonly number[];
  readonly perimeter_mm?: number;
  readonly extrusion_profile_count?: number;
  readonly entity_counts?: Readonly<Record<string, number>>;
  readonly layer_counts?: Readonly<Record<string, number>>;
  readonly entity_record_count?: number;
  readonly skipped_layer_entity_count?: number;
  readonly skipped_non_geometric_count?: number;
  readonly acad_version?: string | null;
  readonly insunits_code?: number | null;
  readonly source_units?: string | null;
  readonly units_source?: string | null;
  readonly length_scale_to_mm?: number | null;
  readonly out_of_plane_entity_count?: number;
  readonly duplicate_segment_count?: number;
  readonly workspace_effect?: string;
  readonly [key: string]: unknown;
}

/** `POST /api/import/igs|iges` success payload (`tools.rs:1978-2040`). */
export interface ImportIgesResult {
  readonly tool?: string;
  readonly supported?: boolean;
  readonly status?: string;
  readonly source?: string;
  readonly format?: string;
  readonly payload_bytes?: number;
  readonly profile_representation?: string;
  readonly degraded?: boolean;
  readonly degraded_reason?: string | null;
  readonly accuracy?: RepresentationAccuracy;
  readonly curve_count?: number;
  readonly line_count?: number;
  readonly arc_count?: number;
  readonly nurbs_curve_count?: number;
  readonly composite_curve_count?: number;
  readonly composite_member_count?: number;
  readonly transformation_count?: number;
  readonly transformed_curve_count?: number;
  readonly not_converted_curve_count?: number;
  readonly skipped_entity_type_counts?: Readonly<Record<string, number>>;
  readonly bbox_min_mm?: readonly number[];
  readonly bbox_max_mm?: readonly number[];
  readonly bbox_includes_control_polygons?: boolean;
  readonly total_length_mm?: number;
  readonly closed_loop_count?: number;
  readonly planar_profile_available?: boolean;
  readonly planar_profile_unavailable_reason?: string | null;
  readonly open_curve_chain_count?: number;
  readonly open_curve_gap_max_mm?: number | null;
  readonly duplicate_segment_count?: number;
  readonly declaration_mismatch?: string | null;
  readonly source_units?: string | null;
  readonly units_source?: string | null;
  readonly length_scale_mm_per_unit?: number | null;
  readonly area_mm2?: number | null;
  readonly profile_count?: number;
  readonly workspace_effect?: string;
  readonly sections?: Readonly<Record<string, unknown>>;
  readonly [key: string]: unknown;
}

/** Optional DXF import tolerances / layer filter (`tools.rs:416-444`). */
export interface ImportDxfOptions {
  readonly endpointToleranceMm?: number;
  readonly chordToleranceMm?: number;
  readonly layers?: readonly string[];
}

/** Raw file payload accepted by the import routes (first byte must not be `{`). */
export type ImportPayload = string | ArrayBuffer | Uint8Array;

/** Raw JSON-RPC envelope of `POST /api/mcp` (normalized client: mcpClient.ts). */
export interface RawJsonRpcEnvelope {
  readonly jsonrpc?: string;
  readonly id?: unknown;
  readonly result?: unknown;
  readonly error?: { readonly code: number; readonly message: string; readonly data?: unknown };
}

/** Constructor options for {@link AetherApi}. */
export interface AetherApiOptions {
  readonly baseUrl?: string;
  readonly fetchImpl?: FetchLike;
  readonly timeoutMs?: number;
  /** Network-only retries after the first attempt (default 1). */
  readonly retries?: number;
  readonly sleep?: (ms: number) => Promise<void>;
}

/** Default per-request deadline for the plain HTTP routes. */
export const API_DEFAULT_TIMEOUT_MS = 60_000;

/* ==========================================================================
 * Pure helpers
 * ========================================================================== */

/**
 * Read the schema a STEP file actually declares.
 *
 * The kernel's own export tool reports `bundle.stp` FILE_SCHEMA as the measured
 * schema (`tools.rs:3913-3922`); the HTTP route only returns bytes, so the UI
 * measures it from those bytes here. A missing declaration is reported as an
 * explicit error, never replaced by a requested flavour.
 */
export function parseStepFileSchema(stepText: string): { schema: string | null; error: string | null } {
  // ISO 10303-21: FILE_SCHEMA(('AUTOMOTIVE_DESIGN { ... }'));
  const match = /FILE_SCHEMA\s*\(\s*\(\s*'([^']+)'/i.exec(stepText);
  if (match && match[1] && match[1].trim().length > 0) {
    return { schema: match[1].trim(), error: null };
  }
  return {
    schema: null,
    error:
      "the returned STEP file declares no readable FILE_SCHEMA; the schema is reported as unknown " +
      "instead of guessing the requested flavour",
  };
}

/** Remove path-hostile characters from a user-provided part name. */
export function sanitizePartName(value: string | null | undefined): string {
  const trimmed = (value ?? "").trim();
  if (trimmed.length === 0) return "AetherPart";
  return trimmed.replace(/[\\/:*?"<>|\u0000-\u001f]+/g, "_").slice(0, 120);
}

/** Byte length of a UTF-8 text payload (for honest receipt sizes). */
export function utf8ByteLength(text: string): number {
  return new TextEncoder().encode(text).byteLength;
}

/** Browser-independent clock used for receipt durations. */
function nowMs(): number {
  if (typeof performance !== "undefined" && typeof performance.now === "function") {
    return performance.now();
  }
  return Date.now();
}

function normalizePayload(payload: ImportPayload): Uint8Array {
  if (typeof payload === "string") return new TextEncoder().encode(payload);
  if (payload instanceof Uint8Array) return payload;
  return new Uint8Array(payload);
}

/** Standard base64 (RFC 4648 §4) of raw bytes — used by the JSON import body form. */
function toBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let offset = 0; offset < bytes.length; offset += chunk) {
    binary += String.fromCharCode(...bytes.subarray(offset, offset + chunk));
  }
  if (typeof btoa === "function") return btoa(binary);
  // Node without btoa: Buffer is available in the vitest/Node runtime only.
  const buffer = (globalThis as { Buffer?: { from: (input: string, encoding: string) => { toString: (enc: string) => string } } }).Buffer;
  if (buffer) return buffer.from(binary, "binary").toString("base64");
  throw new AetherError({
    kind: "transport",
    message: "This runtime cannot encode base64; raw import bodies are the only available form",
    userMessageKey: "error.unknown",
  });
}

function drawingRequestBody(options?: DrawingRequestOptions): Record<string, unknown> {
  const body: Record<string, unknown> = {};
  if (options?.partName) body.part_name = options.partName;
  if (options?.material) body.material = options.material;
  if (options?.date) body.date = options.date;
  if (options?.drawingNumber) body.drawing_number = options.drawingNumber;
  if (options?.revision) body.revision = options.revision;
  if (options?.sectionAxis !== undefined) body.section_axis = options.sectionAxis;
  if (options?.sectionOffsetMm !== undefined) body.section_offset_mm = options.sectionOffsetMm;
  if (options?.includeIso !== undefined) body.include_iso = options.includeIso;
  return body;
}

/* ==========================================================================
 * Client
 * ========================================================================== */

/**
 * Typed client for the kernel's REST surface.
 *
 * Every failure is a normalized {@link AetherError}; every non-2xx response is
 * reported to the diagnostics observer exactly once.
 */
export class AetherApi {
  readonly baseUrl: string;
  private readonly fetchImpl: FetchLike;
  private readonly timeoutMs: number;
  private readonly retries: number;
  private readonly sleep?: (ms: number) => Promise<void>;

  constructor(options: AetherApiOptions = {}) {
    this.baseUrl = (options.baseUrl ?? BACKEND_URL).replace(/\/+$/, "");
    this.fetchImpl = options.fetchImpl ?? ((url, init) => fetch(url, init));
    this.timeoutMs = options.timeoutMs ?? API_DEFAULT_TIMEOUT_MS;
    this.retries = options.retries ?? 1;
    this.sleep = options.sleep;
  }

  private async request(path: string, init: RequestInit): Promise<Response> {
    const method = init.method ?? "GET";
    const context: AetherRequestContext = { path, method, source: "api" };
    const response = await fetchGuarded({
      fetchImpl: this.fetchImpl,
      url: `${this.baseUrl}${path}`,
      init,
      timeoutMs: this.timeoutMs,
      // Only GET/HEAD are repeated; POST endpoints (evaluate/export/import) are
      // never retried blindly (G6 P1-1).
      retries: method === "GET" ? this.retries : 0,
      source: "api",
      path,
      method,
      ...(this.sleep ? { sleep: this.sleep } : {}),
    });
    if (!response.ok) throw await toHttpAetherError(response, context);
    return response;
  }

  private async postJson<T>(path: string, body: unknown): Promise<T> {
    const method = "POST";
    const response = await this.request(path, {
      method,
      headers: { "Content-Type": "application/json", Accept: "application/json" },
      body: JSON.stringify(body ?? {}),
    });
    return parseJsonResponse<T>(response, { path, method, source: "api" });
  }

  private async postRaw<T>(path: string, payload: ImportPayload): Promise<T> {
    const method = "POST";
    const bytes = normalizePayload(payload);
    const response = await this.request(path, {
      method,
      headers: {
        "Content-Type": "application/octet-stream",
        Accept: "application/json",
      },
      // TS 5.7 types `Uint8Array<ArrayBufferLike>` wider than DOM `BodyInit`
      // (ArrayBufferView<ArrayBuffer>); the bytes are a plain copy, so the cast is
      // the documented DOM typing workaround, not a semantic change.
      body: bytes as unknown as BodyInit,
    });
    return parseJsonResponse<T>(response, { path, method, source: "api" });
  }

  /** GET `/api/health` — liveness only; no version/backend-type claim. */
  async health(): Promise<HealthResponse> {
    const path = "/api/health";
    const response = await this.request(path, { method: "GET", headers: { Accept: "application/json" } });
    const body = await parseJsonResponse<Partial<HealthResponse>>(response, {
      path,
      method: "GET",
      source: "api",
    });
    return {
      status: typeof body.status === "string" ? body.status : "unknown",
      kernel: typeof body.kernel === "string" ? body.kernel : "unknown",
    };
  }

  /** POST `/api/evaluate` — evaluate AetherScript, return constructive snapshots. */
  async evaluate(sourceCode: string, options?: { includeMesh?: boolean }): Promise<EvaluateResponse> {
    const request: Record<string, unknown> = { source_code: sourceCode };
    if (options?.includeMesh !== undefined) request.include_mesh = options.includeMesh;
    const body = await this.postJson<Partial<EvaluateResponse>>("/api/evaluate", request);
    return {
      snapshots: Array.isArray(body.snapshots) ? body.snapshots : [],
      parameters: Array.isArray(body.parameters) ? body.parameters : [],
      ...(body.evaluation !== undefined ? { evaluation: body.evaluation } : {}),
      ...(body.mesh_included !== undefined ? { mesh_included: body.mesh_included } : {}),
      ...(body.mesh_omitted_reason !== undefined ? { mesh_omitted_reason: body.mesh_omitted_reason } : {}),
      ...(body.mesh_hint !== undefined ? { mesh_hint: body.mesh_hint } : {}),
      ...(body.response_budget_exceeded !== undefined
        ? { response_budget_exceeded: body.response_budget_exceeded }
        : {}),
    };
  }

  /** GET `/api/anchors` — canonical spatial-anchor list. */
  async listAnchors(): Promise<SpatialAnchorsResponse> {
    const path = "/api/anchors";
    const response = await this.request(path, { method: "GET", headers: { Accept: "application/json" } });
    const body = await parseJsonResponse<Partial<SpatialAnchorsResponse>>(response, {
      path,
      method: "GET",
      source: "api",
    });
    const anchors = Array.isArray(body.anchors) ? body.anchors : [];
    return { anchors, count: typeof body.count === "number" ? body.count : anchors.length };
  }

  /** POST `/api/anchors` — a 409 means the `anchor_id` already exists. */
  async createAnchor(anchor: SpatialAnchorContract): Promise<CreateSpatialAnchorResponse> {
    const body = await this.postJson<Partial<CreateSpatialAnchorResponse>>("/api/anchors", anchor);
    if (!body.anchor) {
      throw new AetherError({
        kind: "transport",
        message: "/api/anchors answered without an anchor payload",
        path: "/api/anchors",
        method: "POST",
        source: "api",
        retryable: false,
        userMessageKey: "error.parse",
        payload: body,
      });
    }
    return { anchor: body.anchor, count: typeof body.count === "number" ? body.count : 1 };
  }

  /** DELETE `/api/anchors/{id}`. */
  async deleteAnchor(anchorId: string): Promise<DeleteSpatialAnchorResponse> {
    if (anchorId.trim().length === 0) throw new RangeError("anchor_id must be a non-empty string");
    const path = `/api/anchors/${encodeURIComponent(anchorId)}`;
    const response = await this.request(path, { method: "DELETE", headers: { Accept: "application/json" } });
    return parseJsonResponse<DeleteSpatialAnchorResponse>(response, {
      path,
      method: "DELETE",
      source: "api",
    });
  }

  /** GET `/api/snapshot/{i}/binary` — raw 64-byte header + arrays. */
  async snapshotBinary(stepIndex: number): Promise<ArrayBuffer> {
    if (!Number.isInteger(stepIndex) || stepIndex < 0) {
      throw new RangeError(`Snapshot index must be a non-negative integer, got ${stepIndex}`);
    }
    const path = `/api/snapshot/${stepIndex}/binary`;
    const response = await this.request(path, { method: "GET", headers: { Accept: "application/octet-stream" } });
    return response.arrayBuffer();
  }

  /** GET `/api/snapshot/{i}/binary` + decode via the frozen backendClient codec. */
  async snapshotMesh(stepIndex: number): Promise<DecodedMeshPacket> {
    return decodeMeshPacket(await this.snapshotBinary(stepIndex));
  }

  /**
   * POST `/api/export/{kind}`.
   *
   * The HTTP route has no JSON receipt: it returns the file bytes. The receipt
   * is therefore measured here — byte length, content type and (for STEP) the
   * schema the returned file really declares. The route ignores `use_ap242`
   * (`server.rs:289` hardcodes `true`), which the receipt states honestly.
   */
  async exportKind(kind: ExportKind, options?: DrawingRequestOptions): Promise<ExportedFile> {
    const meta = EXPORT_META[kind];
    if (!meta) throw new RangeError(`Unknown export kind '${String(kind)}'`);
    const path = `/api/export/${kind}`;
    const partName = sanitizePartName(options?.partName);
    const body = meta.drawingRoute ? drawingRequestBody(options) : { part_name: partName };
    const started = nowMs();
    const response = await this.request(path, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "*/*" },
      body: JSON.stringify(body),
    });
    const content = await safeResponseText(response);
    const durationMs = nowMs() - started;
    const contentType = response.headers?.get?.("content-type") ?? meta.contentType;

    let schema: string | null = null;
    let schemaError: string | null = null;
    let schemaSource: string | null = null;
    let routeNote: string | null = null;
    if (kind === "stp" || kind === "step") {
      const measured = parseStepFileSchema(content);
      schema = measured.schema;
      schemaError = measured.error;
      schemaSource = measured.schema === null ? null : "returned FILE_SCHEMA (measured client-side)";
      routeNote =
        "the HTTP export route always requests use_ap242=true (server.rs:289); use the MCP " +
        "aether_export_manufacturing_bundle tool when the AP242 switch itself must be honoured";
    }

    return {
      kind,
      filename: `${partName}${meta.filenameSuffix}`,
      contentType,
      content,
      bytes: utf8ByteLength(content),
      channel: meta.channel,
      schema,
      schemaError,
      schemaSource,
      routeNote,
      durationMs,
      partName,
    };
  }

  /** POST `/api/drawing/summary` — the parametric drawing metadata face. */
  async drawingSummary(options?: DrawingRequestOptions): Promise<DrawingSummary> {
    return this.postJson<DrawingSummary>("/api/drawing/summary", drawingRequestBody(options));
  }

  /** POST `/api/scan` — parameter sweep / design table. Per-row failures stay HTTP 200. */
  async scan(request: ScanRequest): Promise<ScanResponse> {
    return this.postJson<ScanResponse>("/api/scan", request);
  }

  /** POST `/api/import/stp` (alias `/api/import/step`) with raw file bytes. */
  async importStep(payload: ImportPayload): Promise<ImportStepResult> {
    return this.postRaw<ImportStepResult>("/api/import/stp", payload);
  }

  /**
   * POST `/api/import/dxf`.
   *
   * The raw-body form (`server.rs:666-675`) always uses the kernel's default
   * endpoint/chord tolerances and reads every layer, so when the caller asks
   * for non-default options the JSON form (`dxf_base64` + tolerance/layer
   * fields) is used instead — otherwise the options would be silently ignored.
   */
  async importDxf(payload: ImportPayload, options?: ImportDxfOptions): Promise<ImportDxfResult> {
    const hasOptions =
      options?.endpointToleranceMm !== undefined ||
      options?.chordToleranceMm !== undefined ||
      (options?.layers !== undefined && options.layers.length > 0);
    if (!hasOptions) return this.postRaw<ImportDxfResult>("/api/import/dxf", payload);

    const request: Record<string, unknown> = { dxf_base64: toBase64(normalizePayload(payload)) };
    if (options?.endpointToleranceMm !== undefined) request.endpoint_tolerance_mm = options.endpointToleranceMm;
    if (options?.chordToleranceMm !== undefined) request.chord_tolerance_mm = options.chordToleranceMm;
    if (options?.layers !== undefined && options.layers.length > 0) request.layers = [...options.layers];
    return this.postJson<ImportDxfResult>("/api/import/dxf", request);
  }

  /** POST `/api/import/igs` (alias `/api/import/iges`) with raw IGES bytes. */
  async importIges(payload: ImportPayload): Promise<ImportIgesResult> {
    return this.postRaw<ImportIgesResult>("/api/import/igs", payload);
  }

  /**
   * POST `/api/mcp` — raw JSON-RPC envelope.
   *
   * This is intentionally the unnormalized transport view; UI code should use
   * `McpClient` (mcpClient.ts), which parses the honesty envelope and
   * de-duplicates in-flight calls. Kept here because the route is part of the
   * 14-route surface the delivery layer documents.
   */
  async mcp(request: { method: string; params?: unknown; id?: string | number; jsonrpc?: string }): Promise<RawJsonRpcEnvelope> {
    const path = "/api/mcp";
    const envelope = {
      jsonrpc: request.jsonrpc ?? "2.0",
      id: request.id ?? 1,
      method: request.method,
      params: request.params ?? {},
    };
    const response = await this.request(path, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "application/json" },
      body: JSON.stringify(envelope),
    });
    // The kernel answers HTTP 200 even for JSON-RPC errors, so this is not
    // `parseJsonResponse`'s success/error decision — the envelope says it.
    const text = await safeResponseText(response);
    try {
      const parsed = JSON.parse(text) as RawJsonRpcEnvelope;
      return parsed;
    } catch {
      const error = new AetherError({
        kind: "transport",
        message: "POST /api/mcp answered with an unreadable JSON-RPC envelope",
        path,
        method: "POST",
        source: "api",
        retryable: false,
        userMessageKey: "error.parse",
        detail: text.slice(0, 4000),
      });
      reportAetherError(error);
      throw error;
    }
  }
}

/** Convenience factory (panels/tests inject `fetchImpl`). */
export function createAetherApi(options: AetherApiOptions = {}): AetherApi {
  return new AetherApi(options);
}
