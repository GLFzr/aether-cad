/**
 * AETHER-CAD · Picker (WP-G3)
 * ============================================================================
 * Ray-based face picking, tolerance-based edge picking and rectangle selection.
 *
 * Contract fixes two audit findings directly:
 *  - **VP-4**: a miss returns `null`. The old viewport fell back to
 *    `faces[0]`, which produced "phantom" selections on empty space.
 *  - **VP-2/VP-9**: picking is separated from rendering: this module returns
 *    what is under the cursor; highlight materials are the engine's business.
 *
 * Face identity comes from the kernel's per-triangle `triangle_face_ids`
 * (`meshFaceIds`) so the id can be cross-referenced with `FaceMetadataContract`.
 * Edges use the flattened 7-float polyline stream `[x0,y0,z0,x1,y1,z1,edgeId,…]`.
 * ============================================================================
 */

import * as THREE from "three";
import { projectToScreen, type Vec3Tuple } from "../../../lib/viewportMath";
import type { SelectionFilter } from "../types";

/** Everything the picker needs to know about the rendered solid. */
export interface PickTarget {
  readonly mesh: THREE.Mesh;
  /** Triangle index → face id (may be null: identity falls back to "unknown"). */
  readonly faceIds: ArrayLike<number> | null;
  /** Flattened 7-float segments (`edge_id` in slot 6). */
  readonly edgePolylines: ArrayLike<number> | null;
}

/** A face under the cursor. */
export interface FaceHit {
  readonly kind: "face";
  /** Kernel face id, or null when this geometry carries no face ids (ghost). */
  readonly faceId: number | null;
  readonly faceIndex: number;
  readonly point: THREE.Vector3;
  readonly distance: number;
}

/** An edge within the pixel tolerance. */
export interface EdgeHit {
  readonly kind: "edge";
  readonly edgeId: number;
  readonly point: THREE.Vector3;
  /** Cursor distance in CSS pixels (≤ tolerance). */
  readonly screenDistance: number;
}

/** Union of a pick result. */
export type PickResult = FaceHit | EdgeHit;

/** Screen-space rectangle in CSS pixels (un-normalised corners accepted). */
export interface ScreenRect {
  readonly x0: number;
  readonly y0: number;
  readonly x1: number;
  readonly y1: number;
}

/** Result of a rectangle selection. */
export interface BoxSelection {
  readonly faceIds: number[];
  readonly edgeIds: number[];
}

/** Pick options. */
export interface PickOptions {
  readonly filter?: SelectionFilter;
  /** Edge pick tolerance in CSS pixels (default 6). */
  readonly edgeTolerancePx?: number;
}

/** NDC payload helper. */
export interface NdcPoint {
  readonly x: number;
  readonly y: number;
}

const DEFAULT_EDGE_TOLERANCE_PX = 6;

/** Converts between NDC and CSS pixels and owns the raycasting state. */
export class Picker {
  private readonly raycaster = new THREE.Raycaster();
  private target: PickTarget | null = null;
  private faceCentroids: Map<number, Vec3Tuple> | null = null;

  /** Set (or clear) the pickable solid. Invalidates cached centroids. */
  setTarget(target: PickTarget | null): void {
    this.target = target;
    this.faceCentroids = null;
  }

  /** True when a solid is registered. */
  hasTarget(): boolean {
    return this.target !== null;
  }

  /** Current pick target (read-only use in tests/diagnostics). */
  getTarget(): PickTarget | null {
    return this.target;
  }

  /** Face id for a triangle index, or null when the geometry has no face ids. */
  faceIdForTriangle(triangleIndex: number): number | null {
    if (!this.target || !this.target.faceIds) return null;
    const faceIds = this.target.faceIds;
    if (!Number.isInteger(triangleIndex) || triangleIndex < 0 || triangleIndex >= faceIds.length) {
      return null;
    }
    return Number(faceIds[triangleIndex]);
  }

  /** Number of edge segments available for picking. */
  edgeSegmentCount(): number {
    const polylines = this.target?.edgePolylines;
    if (!polylines) return 0;
    return Math.floor(polylines.length / 7);
  }

  /** Face-centre map (kernel face id → world centroid), computed lazily. */
  getFaceCentroids(): Map<number, Vec3Tuple> {
    if (this.faceCentroids) return this.faceCentroids;
    this.faceCentroids = this.target ? buildFaceCentroids(this.target) : new Map();
    return this.faceCentroids;
  }

  /** Raycast the solid's faces. A miss returns null (never falls back). */
  pickFace(ndc: NdcPoint, camera: THREE.Camera): FaceHit | null {
    const target = this.target;
    if (!target) return null;
    this.raycaster.setFromCamera(new THREE.Vector2(ndc.x, ndc.y), camera);
    const hits = this.raycaster.intersectObject(target.mesh, false);
    const hit = hits[0];
    if (!hit) return null;
    const faceIndex = hit.faceIndex ?? -1;
    return {
      kind: "face",
      faceId: this.faceIdForTriangle(faceIndex),
      faceIndex,
      point: hit.point.clone(),
      distance: hit.distance,
    };
  }

  /** Pick the edge nearest to the cursor within `tolerancePx`. */
  pickEdge(
    ndc: NdcPoint,
    camera: THREE.Camera,
    size: { width: number; height: number },
    tolerancePx = DEFAULT_EDGE_TOLERANCE_PX
  ): EdgeHit | null {
    const target = this.target;
    const polylines = target?.edgePolylines;
    if (!target || !polylines) return null;

    const cursorX = (ndc.x * 0.5 + 0.5) * size.width;
    const cursorY = (-ndc.y * 0.5 + 0.5) * size.height;
    let best: EdgeHit | null = null;

    for (let index = 0; index + 6 < polylines.length; index += 7) {
      const ax = polylines[index];
      const ay = polylines[index + 1];
      const az = polylines[index + 2];
      const bx = polylines[index + 3];
      const by = polylines[index + 4];
      const bz = polylines[index + 5];
      const edgeId = polylines[index + 6];

      const start = projectToScreen([ax, ay, az], camera, size.width, size.height);
      const end = projectToScreen([bx, by, bz], camera, size.width, size.height);
      if (!start.visible && !end.visible) continue;

      const distance = pointToSegmentDistance(cursorX, cursorY, start.x, start.y, end.x, end.y);
      if (distance > tolerancePx) continue;
      if (best && distance >= best.screenDistance) continue;

      const ratio = nearestSegmentRatio(cursorX, cursorY, start.x, start.y, end.x, end.y);
      const point = new THREE.Vector3(
        ax + (bx - ax) * ratio,
        ay + (by - ay) * ratio,
        az + (bz - az) * ratio
      );
      best = { kind: "edge", edgeId: Number(edgeId), point, screenDistance: distance };
    }
    return best;
  }

  /**
   * Pick according to the selection filter.
   *
   * `all` prefers faces (industrial convention: a click on a face is a face
   * pick); edges only win when the filter is `edge` or no face is hit.
   */
  pick(
    ndc: NdcPoint,
    camera: THREE.Camera,
    size: { width: number; height: number },
    options: PickOptions = {}
  ): PickResult | null {
    const filter = options.filter ?? "all";
    const tolerance = options.edgeTolerancePx ?? DEFAULT_EDGE_TOLERANCE_PX;
    if (filter === "edge") return this.pickEdge(ndc, camera, size, tolerance);
    const faceHit = this.pickFace(ndc, camera);
    if (filter === "face") return faceHit;
    return faceHit ?? this.pickEdge(ndc, camera, size, tolerance);
  }

  /** Pick from CSS-pixel coordinates (pointer events). */
  pickAtScreen(
    point: { x: number; y: number },
    camera: THREE.Camera,
    size: { width: number; height: number },
    options: PickOptions = {}
  ): PickResult | null {
    return this.pick(
      {
        x: (point.x / Math.max(size.width, 1)) * 2 - 1,
        y: -(point.y / Math.max(size.height, 1)) * 2 + 1,
      },
      camera,
      size,
      options
    );
  }

  /**
   * Rectangle selection: a face is selected when its centre falls inside the
   * rectangle; an edge when its segment midpoint does (the documented WP-G3
   * approximation — not a full polygon-vs-rect clip).
   */
  boxSelect(
    rect: ScreenRect,
    camera: THREE.Camera,
    size: { width: number; height: number },
    options: PickOptions = {}
  ): BoxSelection {
    const target = this.target;
    if (!target) return { faceIds: [], edgeIds: [] };

    const left = Math.min(rect.x0, rect.x1);
    const right = Math.max(rect.x0, rect.x1);
    const top = Math.min(rect.y0, rect.y1);
    const bottom = Math.max(rect.y0, rect.y1);
    const filter = options.filter ?? "all";

    const faceIds = new Set<number>();
    if (filter !== "edge" && target.faceIds) {
      for (const [faceId, centroid] of this.getFaceCentroids()) {
        const projected = projectToScreen(centroid, camera, size.width, size.height);
        if (!projected.visible) continue;
        if (projected.x < left || projected.x > right) continue;
        if (projected.y < top || projected.y > bottom) continue;
        faceIds.add(faceId);
      }
    }

    const edgeIds = new Set<number>();
    const polylines = target.edgePolylines;
    if (filter !== "face" && polylines) {
      for (let index = 0; index + 6 < polylines.length; index += 7) {
        const midX = (polylines[index] + polylines[index + 3]) / 2;
        const midY = (polylines[index + 1] + polylines[index + 4]) / 2;
        const midZ = (polylines[index + 2] + polylines[index + 5]) / 2;
        const projected = projectToScreen([midX, midY, midZ], camera, size.width, size.height);
        if (!projected.visible) continue;
        if (projected.x < left || projected.x > right) continue;
        if (projected.y < top || projected.y > bottom) continue;
        edgeIds.add(Number(polylines[index + 6]));
      }
    }

    return { faceIds: [...faceIds], edgeIds: [...edgeIds] };
  }
}

/* ==========================================================================
 * Pure helpers (exported for tests)
 * ========================================================================== */

/** Perpendicular distance from a point to a 2D segment (px). */
export function pointToSegmentDistance(
  px: number,
  py: number,
  ax: number,
  ay: number,
  bx: number,
  by: number
): number {
  const dx = bx - ax;
  const dy = by - ay;
  const lengthSquared = dx * dx + dy * dy;
  if (lengthSquared <= 1e-12) return Math.hypot(px - ax, py - ay);
  const t = clamp01(((px - ax) * dx + (py - ay) * dy) / lengthSquared);
  return Math.hypot(px - (ax + dx * t), py - (ay + dy * t));
}

/** Parameter of the nearest point on a 2D segment. */
export function nearestSegmentRatio(
  px: number,
  py: number,
  ax: number,
  ay: number,
  bx: number,
  by: number
): number {
  const dx = bx - ax;
  const dy = by - ay;
  const lengthSquared = dx * dx + dy * dy;
  if (lengthSquared <= 1e-12) return 0;
  return clamp01(((px - ax) * dx + (py - ay) * dy) / lengthSquared);
}

function clamp01(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return value < 0 ? 0 : value > 1 ? 1 : value;
}

/**
 * Build face centroids from a geometry + per-triangle face ids.
 * The centroid of a face is the area-weighted average of its triangle centres
 * approximated by the unweighted mean of triangle centroids (sufficient for
 * rectangle selection; not used for measurement).
 */
export function buildFaceCentroids(target: PickTarget): Map<number, Vec3Tuple> {
  const result = new Map<number, Vec3Tuple>();
  const faceIds = target.faceIds;
  const geometry = target.mesh.geometry;
  const position = geometry.getAttribute("position");
  if (!faceIds || !position) return result;
  const index = geometry.getIndex();
  const triangleCount = index ? Math.floor(index.count / 3) : Math.floor(position.count / 3);
  const sums = new Map<number, { x: number; y: number; z: number; count: number }>();

  for (let triangle = 0; triangle < triangleCount; triangle += 1) {
    const faceId = Number(faceIds[triangle]);
    if (!Number.isFinite(faceId)) continue;
    let centreX = 0;
    let centreY = 0;
    let centreZ = 0;
    for (let corner = 0; corner < 3; corner += 1) {
      const vertexIndex = index ? index.getX(triangle * 3 + corner) : triangle * 3 + corner;
      centreX += position.getX(vertexIndex);
      centreY += position.getY(vertexIndex);
      centreZ += position.getZ(vertexIndex);
    }
    const entry = sums.get(faceId) ?? { x: 0, y: 0, z: 0, count: 0 };
    entry.x += centreX / 3;
    entry.y += centreY / 3;
    entry.z += centreZ / 3;
    entry.count += 1;
    sums.set(faceId, entry);
  }

  for (const [faceId, sum] of sums) {
    if (sum.count === 0) continue;
    result.set(faceId, [sum.x / sum.count, sum.y / sum.count, sum.z / sum.count]);
  }
  return result;
}
