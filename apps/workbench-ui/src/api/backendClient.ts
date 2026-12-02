import type {
  ConstructiveStepSnapshot,
  SpatialAnchorContract,
  UiParameterContract,
} from "../types/contracts";
import { BACKEND_URL } from "../config/runtime";

/**
 * Typed HTTP client for the AETHER-CAD live kernel server.
 *
 * The Rust server is `crates/aether-app/src/server.rs` (default
 * `http://127.0.0.1:7878`) and exposes:
 *   - GET  /api/health
 *   - POST /api/evaluate            { source_code }
 *   - GET  /api/snapshot/:i/binary  64-byte header + zero-copy mesh arrays
 *   - POST /api/export/:kind        { part_name }
 *   - GET/POST /api/anchors, DELETE /api/anchors/:id  (spatial-anchor channel)
 *   - POST /api/mcp                 JSON-RPC (not used by this client yet)
 */

/** Little-endian "AETH" magic written by `pack_snapshot_to_binary_buffer`. */
export const AETHER_MESH_MAGIC = 0x41455448;

/** Size of `BinaryMeshPacketHeader` (asserted to be 64 bytes on the Rust side). */
export const MESH_HEADER_BYTES = 64;

export type FetchLike = (url: string, init?: RequestInit) => Promise<Response>;

export type ManufacturingExportKind = "stp" | "igs" | "dxf" | "hlr_dxf" | "hlr_svg" | "stl";

export interface HealthResponse {
  status: string;
  kernel: string;
}

export interface EvaluateResponse {
  snapshots: ConstructiveStepSnapshot[];
  parameters: UiParameterContract[];
  evaluation?: unknown;
}

export interface ExportResponse {
  filename: string;
  contentType: string;
  content: string;
}

/** `GET /api/anchors` payload: the kernel workspace's canonical anchor list. */
export interface SpatialAnchorsResponse {
  anchors: SpatialAnchorContract[];
  count: number;
}

/** `POST /api/anchors` payload: the stored anchor plus the resulting list size. */
export interface CreateSpatialAnchorResponse {
  anchor: SpatialAnchorContract;
  count: number;
}

export interface BinaryMeshHeader {
  magic: number;
  version: number;
  stepIndex: number;
  vertexCount: number;
  indexCount: number;
  triangleCount: number;
  edgePolylineFloatCount: number;
  hasGhostMesh: boolean;
  ghostVertexCount: number;
  ghostIndexCount: number;
  volumeAfterMm3: number;
  volumeDeltaMm3: number;
}

export interface DecodedMeshArrays {
  positions: Float32Array;
  normals: Float32Array;
  distToIntersection: Float32Array;
  indices: Uint32Array;
}

export interface DecodedMeshPacket extends DecodedMeshArrays {
  header: BinaryMeshHeader;
  triangleFaceIds: Uint32Array;
  edgePolylines: Float32Array;
  ghost: DecodedMeshArrays | null;
  /** Bytes after the declared payload (should be 0 for the Rust encoder). */
  trailingBytes: number;
}

/** Raised for transport/HTTP problems talking to the kernel. */
export class BackendError extends Error {
  readonly status: number | null;

  constructor(message: string, status: number | null = null) {
    super(message);
    this.name = "BackendError";
    this.status = status;
  }
}

/** Raised when the mesh IPC byte stream does not match the 64-byte protocol. */
export class BinaryMeshProtocolError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "BinaryMeshProtocolError";
  }
}

export interface BackendClientOptions {
  baseUrl?: string;
  /** Injectable fetch implementation (defaults to the global fetch at call time). */
  fetchImpl?: FetchLike;
}

function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

/**
 * Decode one `pack_snapshot_to_binary_buffer` packet.
 *
 * Layout (all little-endian):
 *   0..64   header (u32 x10, f64 x2, u32[2] padding)
 *   64..    f32 positions | f32 normals | f32 dist_to_intersection
 *           u32 indices | u32 triangle_face_ids | f32 edge_polylines
 *           followed by the same f32/u32 groups for the optional ghost mesh.
 */
export function decodeMeshPacket(buffer: ArrayBuffer): DecodedMeshPacket {
  if (buffer.byteLength < MESH_HEADER_BYTES) {
    throw new BinaryMeshProtocolError(
      `Mesh packet is ${buffer.byteLength} bytes; expected at least ${MESH_HEADER_BYTES} header bytes.`
    );
  }
  const view = new DataView(buffer);
  const magic = view.getUint32(0, true);
  if (magic !== AETHER_MESH_MAGIC) {
    throw new BinaryMeshProtocolError(
      `Bad mesh packet magic 0x${magic.toString(16).padStart(8, "0")}; expected 0x41455448 ("AETH").`
    );
  }

  const header: BinaryMeshHeader = {
    magic,
    version: view.getUint32(4, true),
    stepIndex: view.getUint32(8, true),
    vertexCount: view.getUint32(12, true),
    indexCount: view.getUint32(16, true),
    triangleCount: view.getUint32(20, true),
    edgePolylineFloatCount: view.getUint32(24, true),
    hasGhostMesh: view.getUint32(28, true) !== 0,
    ghostVertexCount: view.getUint32(32, true),
    ghostIndexCount: view.getUint32(36, true),
    volumeAfterMm3: view.getFloat64(40, true),
    volumeDeltaMm3: view.getFloat64(48, true),
  };

  const { vertexCount, indexCount, triangleCount, edgePolylineFloatCount } = header;
  const ghostVertexCount = header.hasGhostMesh ? header.ghostVertexCount : 0;
  const ghostIndexCount = header.hasGhostMesh ? header.ghostIndexCount : 0;

  // Every array element is 4 bytes wide (f32 or u32).
  const floats = 3 * vertexCount + 3 * vertexCount + vertexCount + edgePolylineFloatCount;
  const ints = indexCount + triangleCount;
  const ghostFloats = 3 * ghostVertexCount + 3 * ghostVertexCount + ghostVertexCount;
  const expectedBytes = MESH_HEADER_BYTES + 4 * (floats + ints + ghostFloats + ghostIndexCount);

  if (buffer.byteLength < expectedBytes) {
    throw new BinaryMeshProtocolError(
      `Mesh packet is truncated: header declares ${expectedBytes} bytes but only ${buffer.byteLength} arrived.`
    );
  }

  let offset = MESH_HEADER_BYTES;
  const takeFloat32 = (count: number): Float32Array => {
    const array = new Float32Array(buffer, offset, count);
    offset += count * 4;
    return array;
  };
  const takeUint32 = (count: number): Uint32Array => {
    const array = new Uint32Array(buffer, offset, count);
    offset += count * 4;
    return array;
  };

  const positions = takeFloat32(3 * vertexCount);
  const normals = takeFloat32(3 * vertexCount);
  const distToIntersection = takeFloat32(vertexCount);
  const indices = takeUint32(indexCount);
  const triangleFaceIds = takeUint32(triangleCount);
  const edgePolylines = takeFloat32(edgePolylineFloatCount);

  let ghost: DecodedMeshArrays | null = null;
  if (header.hasGhostMesh) {
    ghost = {
      positions: takeFloat32(3 * ghostVertexCount),
      normals: takeFloat32(3 * ghostVertexCount),
      distToIntersection: takeFloat32(ghostVertexCount),
      indices: takeUint32(ghostIndexCount),
    };
  }

  return {
    header,
    positions,
    normals,
    distToIntersection,
    indices,
    triangleFaceIds,
    edgePolylines,
    ghost,
    trailingBytes: buffer.byteLength - offset,
  };
}

const EXPORT_EXTENSIONS: Record<ManufacturingExportKind, string> = {
  stp: "stp",
  igs: "igs",
  dxf: "dxf",
  hlr_dxf: "dxf",
  hlr_svg: "svg",
  stl: "stl",
};

export class BackendClient {
  readonly baseUrl: string;
  private readonly fetchImpl: FetchLike;

  constructor(options: BackendClientOptions = {}) {
    this.baseUrl = (options.baseUrl ?? BACKEND_URL).replace(/\/+$/, "");
    this.fetchImpl = options.fetchImpl ?? ((url, init) => fetch(url, init));
  }

  private async request(path: string, init?: RequestInit): Promise<Response> {
    const url = `${this.baseUrl}${path}`;
    let response: Response;
    try {
      response = await this.fetchImpl(url, init);
    } catch (error) {
      throw new BackendError(`Cannot reach AETHER kernel at ${url}: ${errorMessage(error)}`);
    }
    if (!response.ok) {
      let detail = "";
      try {
        detail = (await response.text()).slice(0, 300);
      } catch {
        // Body was not readable; the status alone is still actionable.
      }
      throw new BackendError(
        `AETHER kernel ${path} failed with HTTP ${response.status}${detail ? `: ${detail}` : ""}`,
        response.status
      );
    }
    return response;
  }

  /** GET /api/health — kernel liveness probe. */
  async health(): Promise<HealthResponse> {
    const response = await this.request("/api/health", { method: "GET" });
    const body = (await response.json()) as Partial<HealthResponse> | null;
    if (!body || typeof body.status !== "string") {
      throw new BackendError("/api/health returned an invalid payload (missing 'status').");
    }
    return { status: body.status, kernel: typeof body.kernel === "string" ? body.kernel : "unknown" };
  }

  /** POST /api/evaluate — evaluate AetherScript and return constructive snapshots. */
  async evaluate(sourceCode: string): Promise<EvaluateResponse> {
    const response = await this.request("/api/evaluate", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ source_code: sourceCode }),
    });
    const body = (await response.json()) as Partial<EvaluateResponse> | null;
    if (!body || !Array.isArray(body.snapshots)) {
      throw new BackendError("/api/evaluate returned an invalid payload (missing 'snapshots' array).");
    }
    return {
      snapshots: body.snapshots,
      parameters: Array.isArray(body.parameters) ? body.parameters : [],
      evaluation: body.evaluation,
    };
  }

  /** GET /api/snapshot/:index/binary — fetch and decode one mesh IPC packet. */
  async fetchSnapshotMesh(stepIndex: number): Promise<DecodedMeshPacket> {
    if (!Number.isInteger(stepIndex) || stepIndex < 0) {
      throw new RangeError(`Snapshot index must be a non-negative integer, got ${stepIndex}.`);
    }
    const response = await this.request(`/api/snapshot/${stepIndex}/binary`, { method: "GET" });
    return decodeMeshPacket(await response.arrayBuffer());
  }

  /** GET /api/anchors — read the canonical anchor list owned by the kernel workspace. */
  async fetchSpatialAnchors(): Promise<SpatialAnchorsResponse> {
    const response = await this.request("/api/anchors", { method: "GET" });
    const body = (await response.json()) as Partial<SpatialAnchorsResponse> | null;
    if (!body || !Array.isArray(body.anchors)) {
      throw new BackendError(
        "/api/anchors returned an invalid payload (missing 'anchors' array)."
      );
    }
    return {
      anchors: body.anchors,
      count: typeof body.count === "number" ? body.count : body.anchors.length,
    };
  }

  /** POST /api/anchors — register one viewport anchor. A 409 means the identity exists. */
  async createSpatialAnchor(anchor: SpatialAnchorContract): Promise<SpatialAnchorContract> {
    const response = await this.request("/api/anchors", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(anchor),
    });
    const body = (await response.json()) as Partial<CreateSpatialAnchorResponse> | null;
    const stored = body?.anchor;
    if (!stored || typeof stored.anchor_id !== "string") {
      throw new BackendError("/api/anchors returned an invalid payload (missing 'anchor').");
    }
    return stored;
  }

  /** DELETE /api/anchors/:id — drop one anchor; a 404 means it was already gone. */
  async deleteSpatialAnchor(anchorId: string): Promise<void> {
    if (anchorId.trim().length === 0) {
      throw new RangeError("anchor_id must be a non-empty string.");
    }
    await this.request(`/api/anchors/${encodeURIComponent(anchorId)}`, { method: "DELETE" });
  }

  /** POST /api/export/:kind — export a manufacturing file from the live kernel. */
  async exportManufacturing(
    kind: ManufacturingExportKind,
    partName = "AetherPart"
  ): Promise<ExportResponse> {
    if (!(kind in EXPORT_EXTENSIONS)) {
      throw new RangeError(`Unknown manufacturing export kind '${kind}'.`);
    }
    const response = await this.request(`/api/export/${kind}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ part_name: partName }),
    });
    const content = await response.text();
    const contentType = response.headers?.get?.("content-type") ?? "text/plain";
    return {
      filename: `${partName}_${kind}.${EXPORT_EXTENSIONS[kind]}`,
      contentType,
      content,
    };
  }
}

/** Convenience factory used by the workbench store. */
export function createBackendClient(
  baseUrl?: string,
  fetchImpl?: FetchLike
): BackendClient {
  return new BackendClient({ baseUrl, fetchImpl });
}
