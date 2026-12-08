/**
 * AETHER-CAD · ViewCube geometry (WP-G3)
 * ============================================================================
 * Pure orthographic projection of a unit cube for the SVG ViewCube. No DOM:
 * given the current spherical camera angles it returns the projected face
 * polygons (with depth + visibility) and the eight corner handles.
 *
 * Keeping this pure means the 3D-looking chrome is unit-testable in jsdom and
 * cannot drift from the camera conventions in `lib/viewportMath`.
 * ============================================================================
 */

import {
  STANDARD_VIEW_DIRECTIONS,
  sphericalBasis,
  sphericalDirection,
  type StandardView,
  type Vec3Tuple,
} from "../../lib/viewportMath";
import { CORNER_VIEW_DIRECTIONS, type CornerView } from "./types";

/** Short face labels used inside the cube (CAD convention: English). */
export const CUBE_FACE_LABELS: Readonly<Record<StandardView, string>> = {
  front: "FRONT",
  back: "BACK",
  left: "LEFT",
  right: "RIGHT",
  top: "TOP",
  bottom: "BOTTOM",
  iso: "ISO",
};

/** One projected cube face. */
export interface CubeFaceProjection {
  readonly id: StandardView;
  readonly label: string;
  /** Four screen points (SVG user units). */
  readonly polygon: ReadonlyArray<readonly [number, number]>;
  /** Where the face label is drawn. */
  readonly labelPoint: readonly [number, number];
  /** Dot(faceNormal, cameraDirection): larger = closer to the camera. */
  readonly depth: number;
  readonly visible: boolean;
}

/** One projected corner handle. */
export interface CubeCornerProjection {
  readonly id: CornerView;
  readonly label: string;
  readonly direction: Vec3Tuple;
  readonly x: number;
  readonly y: number;
  readonly depth: number;
  readonly visible: boolean;
}

/** Full projection result. */
export interface CubeProjection {
  readonly faces: CubeFaceProjection[];
  readonly corners: CubeCornerProjection[];
}

/** Projected axis arrow for the triad. */
export interface AxisProjection {
  readonly axis: "x" | "y" | "z";
  readonly x: number;
  readonly y: number;
  readonly depth: number;
}

const FACE_IDS: readonly StandardView[] = [
  "front",
  "back",
  "left",
  "right",
  "top",
  "bottom",
] as const;

/** Screen scale: the cube fits within `size` including its diagonal. */
function cubeScale(size: number): number {
  return (size * 0.5 - 4) / Math.sqrt(3);
}

/** Orthonormal pair spanning the plane of an axis-aligned face normal. */
function facePlaneAxes(normal: Vec3Tuple): { u: Vec3Tuple; v: Vec3Tuple } {
  const absX = Math.abs(normal[0]);
  const absY = Math.abs(normal[1]);
  const absZ = Math.abs(normal[2]);
  const helper: Vec3Tuple =
    absX <= absY && absX <= absZ ? [1, 0, 0] : absY <= absZ ? [0, 1, 0] : [0, 0, 1];
  const cross = (a: Vec3Tuple, b: Vec3Tuple): Vec3Tuple => [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
  const normalize = (value: Vec3Tuple): Vec3Tuple => {
    const length = Math.hypot(value[0], value[1], value[2]) || 1;
    return [value[0] / length, value[1] / length, value[2] / length];
  };
  const u = normalize(cross(helper, normal));
  const v = normalize(cross(normal, u));
  return { u, v };
}

function dot(a: Vec3Tuple, b: Vec3Tuple): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

/**
 * Project the cube for the given camera orientation.
 * `theta`/`phi` are the orbit angles from `lib/viewportMath` (Z-up).
 */
export function projectViewCube(theta: number, phi: number, size = 96): CubeProjection {
  const centre = size / 2;
  const scale = cubeScale(size);
  const basis = sphericalBasis(theta, phi);
  const cameraDirection = sphericalDirection(theta, phi);

  const project = (point: Vec3Tuple): [number, number] => [
    centre + dot(point, basis.right) * scale,
    centre - dot(point, basis.up) * scale,
  ];

  const faces: CubeFaceProjection[] = FACE_IDS.map((id) => {
    const normal = STANDARD_VIEW_DIRECTIONS[id];
    const { u, v } = facePlaneAxes(normal);
    const vertices: Vec3Tuple[] = [
      [normal[0] - u[0] - v[0], normal[1] - u[1] - v[1], normal[2] - u[2] - v[2]],
      [normal[0] + u[0] - v[0], normal[1] + u[1] - v[1], normal[2] + u[2] - v[2]],
      [normal[0] + u[0] + v[0], normal[1] + u[1] + v[1], normal[2] + u[2] + v[2]],
      [normal[0] - u[0] + v[0], normal[1] - u[1] + v[1], normal[2] - u[2] + v[2]],
    ];
    const polygon = vertices.map(project);
    const centrePoint = vertices.reduce<Vec3Tuple>(
      (sum, vertex) => [sum[0] + vertex[0] / 4, sum[1] + vertex[1] / 4, sum[2] + vertex[2] / 4],
      [0, 0, 0]
    );
    return {
      id,
      label: CUBE_FACE_LABELS[id],
      polygon,
      labelPoint: project(centrePoint),
      depth: dot(centrePoint, cameraDirection),
      visible: dot(normal, cameraDirection) > 0.05,
    };
  }).sort((left, right) => left.depth - right.depth);

  const cornerEntries = Object.entries(CORNER_VIEW_DIRECTIONS) as Array<[CornerView, Vec3Tuple]>;
  const corners: CubeCornerProjection[] = cornerEntries
    .map(([id, rawDirection]) => {
      const length = Math.hypot(rawDirection[0], rawDirection[1], rawDirection[2]) || 1;
      const direction: Vec3Tuple = [
        rawDirection[0] / length,
        rawDirection[1] / length,
        rawDirection[2] / length,
      ];
      const [x, y] = project(rawDirection);
      return {
        id,
        label: cornerLabelZh(id),
        direction,
        x,
        y,
        depth: dot(direction, cameraDirection),
        visible: dot(direction, cameraDirection) > 0.1,
      };
    })
    .sort((left, right) => left.depth - right.depth);

  return { faces, corners };
}

/** Axis arrows for the corner triad (screen-space offsets, px). */
export function projectAxisDirections(theta: number, phi: number, length = 13): AxisProjection[] {
  const basis = sphericalBasis(theta, phi);
  const axes: Array<{ axis: "x" | "y" | "z"; direction: Vec3Tuple }> = [
    { axis: "x", direction: [1, 0, 0] },
    { axis: "y", direction: [0, 1, 0] },
    { axis: "z", direction: [0, 0, 1] },
  ];
  return axes.map(({ axis, direction }) => ({
    axis,
    x: dot(direction, basis.right) * length,
    y: -dot(direction, basis.up) * length,
    depth: dot(direction, basis.forward),
  }));
}

/** Chinese label for a corner view, e.g. `front-right-top` → 前右上`. */
export function cornerLabelZh(id: CornerView): string {
  const parts = id.split("-");
  const map: Record<string, string> = {
    front: "前",
    back: "后",
    left: "左",
    right: "右",
    top: "上",
    bottom: "下",
  };
  return parts.map((part) => map[part] ?? part).join("");
}
