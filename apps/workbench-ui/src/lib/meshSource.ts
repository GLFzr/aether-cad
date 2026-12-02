/**
 * Render-source resolution for the 3D viewport.
 *
 * Two geometry paths exist and both must stay working:
 *
 *  1. `binary` — the zero-copy packet streamed by `GET /api/snapshot/:i/binary`
 *     (`crates/aether-app/src/commands.rs::pack_snapshot_to_binary_buffer`).
 *     The decoded arrays are `Float32Array`/`Uint32Array` views that alias the
 *     received `ArrayBuffer`, so three.js can upload them without any per-vertex
 *     JavaScript objects.
 *  2. `json` — the legacy tessellation embedded in `/api/evaluate` snapshots.
 *     This is the documented fallback: if no binary packet is loaded (mock mode,
 *     kernel without the binary endpoint, or a failed fetch) the viewport keeps
 *     rendering the JSON mesh instead of going blank.
 */

import type { DecodedMeshArrays, DecodedMeshPacket } from "../api/backendClient";
import type { ConstructiveStepSnapshot } from "../types/contracts";

/** Arrays one solid needs to become a `THREE.BufferGeometry`. */
export interface RenderMeshArrays {
  positions: Float32Array | number[];
  normals: Float32Array | number[];
  indices: Float32Array | number[] | Uint32Array;
  triangleFaceIds: Float32Array | number[] | Uint32Array;
  /** Flattened `[x0, y0, z0, x1, y1, z1, edge_id, ...]` line segments. */
  edgePolylines: Float32Array | number[];
}

/** Where the geometry currently rendered for a step came from. */
export type RenderMeshOrigin = "binary" | "json";

export interface RenderMeshSource {
  origin: RenderMeshOrigin;
  main: RenderMeshArrays;
  /** Optional translucent tool volume (the "ghost" of a subtractive feature). */
  ghost: RenderMeshArrays | null;
}

function fromDecoded(
  arrays: DecodedMeshArrays,
  triangleFaceIds: Float32Array | number[] | Uint32Array,
  edgePolylines: Float32Array | number[]
): RenderMeshArrays {
  return {
    positions: arrays.positions,
    normals: arrays.normals,
    indices: arrays.indices,
    triangleFaceIds,
    edgePolylines,
  };
}

function fromSnapshot(snapshot: ConstructiveStepSnapshot): RenderMeshArrays {
  const mesh = snapshot.main_solid_mesh;
  return {
    positions: mesh.positions,
    normals: mesh.normals,
    indices: mesh.indices,
    triangleFaceIds: mesh.triangle_face_ids,
    edgePolylines: mesh.edge_polylines,
  };
}

/**
 * Pick the geometry to render for `snapshot`.
 *
 * The decoded binary packet wins when present; otherwise the JSON payload in the
 * snapshot is used. Returns `null` when neither carries geometry.
 */
export function resolveMeshSource(
  snapshot: ConstructiveStepSnapshot | undefined,
  decoded: DecodedMeshPacket | null
): RenderMeshSource | null {
  if (decoded && decoded.positions.length > 0) {
    const ghost = decoded.ghost;
    return {
      origin: "binary",
      main: fromDecoded(decoded, decoded.triangleFaceIds, decoded.edgePolylines),
      // The wire protocol only carries positions/normals/distance/indices for the
      // ghost, so it never has per-triangle face ids or polylines of its own.
      ghost: ghost && ghost.positions.length > 0 ? fromDecoded(ghost, [], []) : null,
    };
  }
  if (!snapshot) return null;
  const ghostMesh = snapshot.ghost_tool_mesh;
  return {
    origin: "json",
    main: fromSnapshot(snapshot),
    ghost: ghostMesh
      ? {
          positions: ghostMesh.positions,
          normals: ghostMesh.normals,
          indices: ghostMesh.indices,
          triangleFaceIds: ghostMesh.triangle_face_ids,
          edgePolylines: ghostMesh.edge_polylines,
        }
      : null,
  };
}

/**
 * Apply the timeline-growth animation to a copy of the positions.
 *
 * The decoded binary arrays alias the network buffer and must never be mutated,
 * so animation only copies when the growth factor is actually not 1. At the
 * normal end-state this returns the original array (still zero-copy).
 */
export function scalePositionsForGrowth(
  positions: Float32Array | number[],
  growthProgress: number
): Float32Array | number[] {
  const growth = Math.max(0.1, growthProgress);
  if (growth >= 0.999999) return positions;
  const scaled = Float32Array.from(positions);
  for (let i = 2; i < scaled.length; i += 3) {
    scaled[i] *= growth;
  }
  return scaled;
}

/**
 * Deterministic three.js resource tracker.
 *
 * The viewport rebuilds its scene whenever the active step changes; every
 * `BufferGeometry`/material created for the old step must be disposed or the
 * underlying GPU buffers leak once per switch. The component tracks them here
 * and disposes the whole generation in the effect cleanup.
 */
export interface DisposalRegistry {
  track<T extends { dispose(): void }>(resource: T): T;
  disposeAll(): number;
}

export function createDisposalRegistry(): DisposalRegistry {
  const resources: { dispose(): void }[] = [];
  return {
    track<T extends { dispose(): void }>(resource: T): T {
      resources.push(resource);
      return resource;
    },
    disposeAll(): number {
      const count = resources.length;
      for (const resource of resources) {
        resource.dispose();
      }
      resources.length = 0;
      return count;
    },
  };
}
