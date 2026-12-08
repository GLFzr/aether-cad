/**
 * Picker tests: face identity, "miss never falls back" (audit VP-4), edge
 * tolerance picking, rectangle selection and centre computation.
 */

import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { projectToScreen } from "../../../../lib/viewportMath";
import {
  Picker,
  buildFaceCentroids,
  pointToSegmentDistance,
  type PickTarget,
} from "../Picker";

const SIZE = { width: 800, height: 600 };
const EDGE_POLYLINES = [
  -50, -50, 0, 50, -50, 0, 1,
  50, -50, 0, 50, 50, 0, 2,
  50, 50, 0, -50, 50, 0, 3,
  -50, 50, 0, -50, -50, 0, 4,
];

function makeCamera(): THREE.PerspectiveCamera {
  const camera = new THREE.PerspectiveCamera(42, SIZE.width / SIZE.height, 0.1, 10000);
  camera.position.set(0, 0, 200);
  camera.up.set(0, 1, 0);
  camera.lookAt(0, 0, 0);
  camera.updateMatrixWorld(true);
  return camera;
}

function makeTarget(faceIds: ArrayLike<number> | null = [7, 9]): PickTarget {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute(
    "position",
    new THREE.Float32BufferAttribute(
      [-50, -50, 0, 50, -50, 0, 50, 50, 0, -50, 50, 0],
      3
    )
  );
  geometry.setIndex([0, 1, 2, 0, 2, 3]);
  const material = new THREE.MeshBasicMaterial();
  const mesh = new THREE.Mesh(geometry, material);
  mesh.updateMatrixWorld(true);
  return { mesh, faceIds, edgePolylines: EDGE_POLYLINES };
}

describe("Picker", () => {
  it("hits the solid under the cursor and maps the triangle to its kernel face id", () => {
    const picker = new Picker();
    picker.setTarget(makeTarget());
    const hit = picker.pickFace({ x: 0, y: 0 }, makeCamera());
    expect(hit).not.toBeNull();
    expect(hit?.faceId === 7 || hit?.faceId === 9).toBe(true);
    expect(hit?.point.z).toBeCloseTo(0, 5);
    expect(hit?.distance).toBeCloseTo(200, 5);
  });

  it("returns null on a miss (no phantom faces[0] fallback — audit VP-4)", () => {
    const picker = new Picker();
    picker.setTarget(makeTarget());
    expect(picker.pickFace({ x: 0.98, y: 0.98 }, makeCamera())).toBeNull();
    expect(picker.pickFace({ x: 0, y: 0 }, makeCamera())).not.toBeNull();
  });

  it("maps triangle indices with bounds checks and survives missing face ids", () => {
    const picker = new Picker();
    picker.setTarget(makeTarget());
    expect(picker.faceIdForTriangle(0)).toBe(7);
    expect(picker.faceIdForTriangle(1)).toBe(9);
    expect(picker.faceIdForTriangle(9)).toBeNull();
    expect(picker.faceIdForTriangle(-1)).toBeNull();

    const withoutIds = new Picker();
    withoutIds.setTarget(makeTarget(null));
    expect(withoutIds.faceIdForTriangle(0)).toBeNull();
    expect(withoutIds.pickFace({ x: 0, y: 0 }, makeCamera())?.faceId).toBeNull();
  });

  it("picks the nearest edge within the pixel tolerance", () => {
    const picker = new Picker();
    picker.setTarget(makeTarget());
    const camera = makeCamera();
    const midpoint = projectToScreen([0, -50, 0], camera, SIZE.width, SIZE.height);
    const ndc = {
      x: (midpoint.x / SIZE.width) * 2 - 1,
      y: -(midpoint.y / SIZE.height) * 2 + 1,
    };
    const hit = picker.pickEdge(ndc, camera, SIZE, 6);
    expect(hit?.edgeId).toBe(1);
    expect(hit?.screenDistance).toBeLessThanOrEqual(6);

    // A point far away from any edge must not pick one.
    expect(picker.pickEdge({ x: 0, y: 0 }, camera, SIZE, 6)).toBeNull();
  });

  it("honours the selection filter", () => {
    const picker = new Picker();
    picker.setTarget(makeTarget());
    const camera = makeCamera();
    expect(picker.pick({ x: 0, y: 0 }, camera, SIZE, { filter: "face" })?.kind).toBe("face");
    expect(picker.pick({ x: 0, y: 0 }, camera, SIZE, { filter: "edge" })).toBeNull();
  });

  it("selects faces whose centre falls inside the rectangle", () => {
    const picker = new Picker();
    picker.setTarget(makeTarget());
    const camera = makeCamera();
    const all = picker.boxSelect({ x0: 0, y0: 0, x1: SIZE.width, y1: SIZE.height }, camera, SIZE);
    expect(all.faceIds.length).toBe(2);
    expect(all.faceIds).toContain(7);
    expect(all.faceIds).toContain(9);

    const empty = picker.boxSelect({ x0: 0, y0: 0, x1: 2, y1: 2 }, camera, SIZE);
    expect(empty.faceIds).toHaveLength(0);
  });

  it("builds face centroids from the rendered geometry", () => {
    const centroids = buildFaceCentroids(makeTarget());
    expect(centroids.size).toBe(2);
    // Triangle 0 of the quad: (-50,-50) (50,-50) (50,50) → centre (16.67, -16.67).
    expect(centroids.get(7)?.[0]).toBeCloseTo(16.666, 2);
    expect(centroids.get(7)?.[1]).toBeCloseTo(-16.666, 2);
  });

  it("computes point-to-segment distance exactly", () => {
    expect(pointToSegmentDistance(0, 0, -10, 0, 10, 0)).toBeCloseTo(0, 6);
    expect(pointToSegmentDistance(0, 5, -10, 0, 10, 0)).toBeCloseTo(5, 6);
    expect(pointToSegmentDistance(20, 0, -10, 0, 10, 0)).toBeCloseTo(10, 6);
  });
});
