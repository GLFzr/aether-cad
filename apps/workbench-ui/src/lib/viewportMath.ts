/**
 * AETHER-CAD · Viewport math (pure functions, no React, no WebGL)
 * ============================================================================
 * Every camera/overlay/measurement number in the 3D viewport is derived here so
 * the engine stays unit-testable in jsdom (no GPU required). The conventions are
 * frozen for WP-G3 and documented in `docs/evidence/gui_waves/WP-G3/REPORT.md`:
 *
 *   - **Z-up**, millimetres. The orbit camera is parametrised spherically:
 *       direction(target → camera) = (sinφ·cosθ, sinφ·sinθ, cosφ)
 *     so `phi = 0` is the TOP view and `phi = π` the BOTTOM view.
 *   - Orthographic projection shares the same `radius` by deriving its half
 *     height as `radius · tan(fov/2)`, which keeps apparent size stable when the
 *     user toggles perspective/orthographic.
 *   - `projectToScreen` returns CSS pixels (y down) for DOM overlays.
 *
 * No token colours, no DOM, no three.js scene objects: input → output only.
 */

import { Vector3, type Camera } from "three";
import { formatNumber } from "./format";

/** Plain 3-vector tuple (mm). */
export type Vec3Tuple = [number, number, number];

/** Canonical standard views (the ViewCube + `1..7` keys map onto these). */
export type StandardView = "front" | "back" | "left" | "right" | "top" | "bottom" | "iso";

/** Standard views in keyboard order (`1` = front … `7` = iso). */
export const STANDARD_VIEWS: readonly StandardView[] = [
  "front",
  "back",
  "left",
  "right",
  "top",
  "bottom",
  "iso",
] as const;

/** Unit direction (target → camera) for each standard view, in Z-up space. */
export const STANDARD_VIEW_DIRECTIONS: Readonly<Record<StandardView, Vec3Tuple>> = {
  front: [0, -1, 0],
  back: [0, 1, 0],
  left: [-1, 0, 0],
  right: [1, 0, 0],
  top: [0, 0, 1],
  bottom: [0, 0, -1],
  iso: [1 / Math.sqrt(3), -1 / Math.sqrt(3), 1 / Math.sqrt(3)],
};

/** Spherical orbit state (all angles in radians). */
export interface SphericalCameraState {
  target: Vec3Tuple;
  radius: number;
  /** Azimuth around +Z. */
  theta: number;
  /** Polar angle from +Z (0 = top, π = bottom). */
  phi: number;
}

/** Orbit clamp: never let φ reach the exact pole during free orbit. */
export const PHI_ORBIT_MARGIN = 0.02;

/** Radius clamp used before a model is loaded. */
export const DEFAULT_RADIUS = 250;

/** Default camera field of view (degrees, vertical). */
export const DEFAULT_FOV_DEG = 42;

/** Standard camera transition duration (ms); reduced motion turns it into 0. */
export const CAMERA_ANIMATION_MS = 180;

/** Screen-space projection of a world point. */
export interface ScreenPoint {
  /** CSS pixel X (origin = viewport left). */
  x: number;
  /** CSS pixel Y (origin = viewport top). */
  y: number;
  /** Normalised device depth (-1 near … 1 far). */
  depth: number;
  /** False when the point is behind the camera or outside its clip range. */
  visible: boolean;
}

const EPSILON = 1e-9;
const DEG_TO_RAD = Math.PI / 180;
const RAD_TO_DEG = 180 / Math.PI;

/** Numeric clamp; non-finite input falls back to `min`. */
export function clampNumber(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return value < min ? min : value > max ? max : value;
}

/** Degrees → radians. */
export function degToRad(degrees: number): number {
  return degrees * DEG_TO_RAD;
}

/** Radians → degrees. */
export function radToDeg(radians: number): number {
  return radians * RAD_TO_DEG;
}

/** True when all three components are finite numbers. */
export function isFiniteVec3(value: Vec3Tuple): boolean {
  return value.every((component) => Number.isFinite(component));
}

/** Unit direction from the orbit target towards the camera. */
export function sphericalDirection(theta: number, phi: number): Vec3Tuple {
  const sinPhi = Math.sin(phi);
  return [sinPhi * Math.cos(theta), sinPhi * Math.sin(theta), Math.cos(phi)];
}

/** World position of the camera for a spherical state. */
export function cameraPositionOf(state: SphericalCameraState): Vec3Tuple {
  const [dx, dy, dz] = sphericalDirection(state.theta, state.phi);
  return [
    state.target[0] + state.radius * dx,
    state.target[1] + state.radius * dy,
    state.target[2] + state.radius * dz,
  ];
}

/** Orthonormal camera basis for an orbit state (Z-up, right-handed). */
export function sphericalBasis(
  theta: number,
  phi: number
): { right: Vec3Tuple; up: Vec3Tuple; forward: Vec3Tuple } {
  const sinTheta = Math.sin(theta);
  const cosTheta = Math.cos(theta);
  const sinPhi = Math.sin(phi);
  const cosPhi = Math.cos(phi);
  // Camera space: right = (-sinθ, cosθ, 0) — always valid, even at the poles.
  const right: Vec3Tuple = [-sinTheta, cosTheta, 0];
  // forward = target − camera (unit): -direction.
  const forward: Vec3Tuple = [-sinPhi * cosTheta, -sinPhi * sinTheta, -cosPhi];
  // up = right × forward (unit for all θ/φ; no degeneracy at the poles).
  const up: Vec3Tuple = [
    right[1] * forward[2] - right[2] * forward[1],
    right[2] * forward[0] - right[0] * forward[2],
    right[0] * forward[1] - right[1] * forward[0],
  ];
  return { right, up, forward };
}

/** Camera up vector for an orbit state (exported for tests/diagnostics). */
export function cameraUpOf(theta: number, phi: number): Vec3Tuple {
  return sphericalBasis(theta, phi).up;
}

/** Convert a unit direction (target → camera) into (theta, phi). */
export function directionToAngles(direction: Vec3Tuple): { theta: number; phi: number } {
  const length = Math.hypot(direction[0], direction[1], direction[2]);
  if (!Number.isFinite(length) || length < EPSILON) {
    return { theta: 0, phi: Math.PI / 2 };
  }
  const x = direction[0] / length;
  const y = direction[1] / length;
  const z = clampNumber(direction[2] / length, -1, 1);
  return { theta: Math.atan2(y, x), phi: Math.acos(z) };
}

/** Shortest signed angular delta from `from` to `to` (radians, −π … π). */
export function shortestAngleDelta(from: number, to: number): number {
  let delta = (to - from) % (Math.PI * 2);
  if (delta > Math.PI) delta -= Math.PI * 2;
  if (delta < -Math.PI) delta += Math.PI * 2;
  return delta;
}

/** Ease used by all camera/viewcube transitions (fast start, gentle stop). */
export function easeOutCubic(t: number): number {
  const clamped = clampNumber(t, 0, 1);
  const inverse = 1 - clamped;
  return 1 - inverse * inverse * inverse;
}

/** Linear interpolation between two spherical states (shortest θ path). */
export function lerpSphericalState(
  from: SphericalCameraState,
  to: SphericalCameraState,
  t: number
): SphericalCameraState {
  const k = clampNumber(t, 0, 1);
  const theta = from.theta + shortestAngleDelta(from.theta, to.theta) * k;
  return {
    target: [
      from.target[0] + (to.target[0] - from.target[0]) * k,
      from.target[1] + (to.target[1] - from.target[1]) * k,
      from.target[2] + (to.target[2] - from.target[2]) * k,
    ],
    radius: from.radius + (to.radius - from.radius) * k,
    theta,
    phi: from.phi + (to.phi - from.phi) * k,
  };
}

/** Camera distance that fits a bounding sphere for the given fov/aspect. */
export function fitDistanceForSphere(
  sphereRadius: number,
  fovDeg: number,
  aspect: number,
  padding = 1.2
): number {
  const safeRadius = Math.max(sphereRadius, EPSILON);
  const safeAspect = Math.max(aspect, EPSILON);
  const verticalFov = degToRad(clampNumber(fovDeg, 1, 179));
  const horizontalFov = 2 * Math.atan(Math.tan(verticalFov / 2) * safeAspect);
  const fitFov = Math.min(verticalFov, horizontalFov);
  const distance = (safeRadius * Math.max(padding, 1)) / Math.max(Math.sin(fitFov / 2), EPSILON);
  return Number.isFinite(distance) && distance > EPSILON ? distance : DEFAULT_RADIUS;
}

/** Wheel delta → multiplicative zoom factor (deltaY < 0 zooms in). */
export function zoomFactorForWheel(deltaY: number, sensitivity = 0.0015): number {
  const clampedDelta = clampNumber(deltaY, -1000, 1000);
  return clampNumber(Math.exp(clampedDelta * sensitivity), 0.2, 5);
}

/**
 * Cursor-anchored zoom.
 *
 * Keeps the world point `anchor` at the same screen position while scaling the
 * camera distance by `factor`. Derivation (perspective and orthographic share it
 * because ortho half-height is proportional to radius):
 *
 *   target' = target + (1 − f)·(anchor − target)
 *   radius' = f · radius
 *   camera' = target' + radius'·direction = camera + (1 − f)·(anchor − camera)
 *
 * so `anchor − camera` simply scales by `f` and its projection is invariant.
 */
export function applyAnchoredZoom(
  state: SphericalCameraState,
  anchor: Vec3Tuple,
  factor: number,
  minRadius = 0.01,
  maxRadius = 1_000_000
): SphericalCameraState {
  const f = clampNumber(factor, 0.05, 20);
  return {
    target: [
      state.target[0] + (1 - f) * (anchor[0] - state.target[0]),
      state.target[1] + (1 - f) * (anchor[1] - state.target[1]),
      state.target[2] + (1 - f) * (anchor[2] - state.target[2]),
    ],
    radius: clampNumber(state.radius * f, minRadius, maxRadius),
    theta: state.theta,
    phi: state.phi,
  };
}

/** Orbit by screen-space pixel deltas. */
export function orbitState(
  state: SphericalCameraState,
  dxPixels: number,
  dyPixels: number,
  radiansPerPixel = 0.008
): SphericalCameraState {
  return {
    ...state,
    theta: state.theta - dxPixels * radiansPerPixel,
    phi: clampNumber(
      state.phi - dyPixels * radiansPerPixel,
      PHI_ORBIT_MARGIN,
      Math.PI - PHI_ORBIT_MARGIN
    ),
  };
}

/** World units covered by one vertical pixel at the orbit target depth. */
export function worldUnitsPerPixel(radius: number, fovDeg: number, viewportHeight: number): number {
  const height = Math.max(viewportHeight, 1);
  return (2 * Math.max(radius, EPSILON) * Math.tan(degToRad(fovDeg) / 2)) / height;
}

/** Pan: move the target opposite to the drag, in the screen plane. */
export function panState(
  state: SphericalCameraState,
  dxPixels: number,
  dyPixels: number,
  fovDeg: number,
  viewportHeight: number
): SphericalCameraState {
  const perPixel = worldUnitsPerPixel(state.radius, fovDeg, viewportHeight);
  const { right, up } = sphericalBasis(state.theta, state.phi);
  return {
    ...state,
    target: [
      state.target[0] - right[0] * dxPixels * perPixel + up[0] * dyPixels * perPixel,
      state.target[1] - right[1] * dxPixels * perPixel + up[1] * dyPixels * perPixel,
      state.target[2] - right[2] * dxPixels * perPixel + up[2] * dyPixels * perPixel,
    ],
  };
}

/**
 * Project a world point to CSS pixels.
 *
 * `visible` is false for points behind the camera or outside the depth range;
 * callers must still lay out the element (or hide it) — never print NaN.
 */
export function projectToScreen(
  point: Vec3Tuple | Vector3,
  camera: Camera,
  width: number,
  height: number
): ScreenPoint {
  const world = Array.isArray(point)
    ? new Vector3(point[0], point[1], point[2])
    : new Vector3(point.x, point.y, point.z);
  camera.updateMatrixWorld();
  const view = world.clone().applyMatrix4(camera.matrixWorldInverse);
  const ndc = world.clone().project(camera);
  const inFront = view.z < 0;
  const inRange = ndc.z >= -1 && ndc.z <= 1;
  return {
    x: (ndc.x * 0.5 + 0.5) * width,
    y: (-ndc.y * 0.5 + 0.5) * height,
    depth: ndc.z,
    visible: inFront && inRange && Number.isFinite(ndc.x) && Number.isFinite(ndc.y),
  };
}

/** Euclidean distance between two points (mm). */
export function measureDistance(a: Vec3Tuple, b: Vec3Tuple): number {
  return Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
}

/**
 * Angle at `vertex` between `vertex→a` and `vertex→c`, in degrees.
 * Returns `null` for degenerate input (a or c coincides with the vertex).
 */
export function measureAngleDegrees(a: Vec3Tuple, vertex: Vec3Tuple, c: Vec3Tuple): number | null {
  const ab: Vec3Tuple = [a[0] - vertex[0], a[1] - vertex[1], a[2] - vertex[2]];
  const cb: Vec3Tuple = [c[0] - vertex[0], c[1] - vertex[1], c[2] - vertex[2]];
  const lengthAb = Math.hypot(ab[0], ab[1], ab[2]);
  const lengthCb = Math.hypot(cb[0], cb[1], cb[2]);
  if (lengthAb < EPSILON || lengthCb < EPSILON) return null;
  const dot = (ab[0] * cb[0] + ab[1] * cb[1] + ab[2] * cb[2]) / (lengthAb * lengthCb);
  return radToDeg(Math.acos(clampNumber(dot, -1, 1)));
}

/**
 * Measurement label.
 *
 * Honesty: picked points lie on the *tessellated* mesh, so the value is a mesh
 * estimate — the label says so (plan §7 G-7; capability matrix H14).
 */
export function formatGridLength(mm: number): string {
  return `≈ ${formatNumber(mm, 2)} mm · 网格精度`;
}

/** Angle measurement label (same mesh-precision caveat). */
export function formatGridAngle(degrees: number): string {
  return `≈ ${formatNumber(degrees, 1)}° · 网格精度`;
}

/** Match a spherical orientation to a standard view (tolerance on direction). */
export function matchStandardView(theta: number, phi: number, tolerance = 1e-3): StandardView | null {
  const direction = sphericalDirection(theta, phi);
  let best: StandardView | null = null;
  let bestDot = 1 - tolerance;
  for (const view of STANDARD_VIEWS) {
    const target = STANDARD_VIEW_DIRECTIONS[view];
    const dot =
      direction[0] * target[0] + direction[1] * target[1] + direction[2] * target[2];
    if (dot >= bestDot) {
      best = view;
      bestDot = dot;
    }
  }
  return best;
}

/** True when the state is safe to hand to three.js (finite + positive radius). */
export function isUsableSphericalState(state: SphericalCameraState): boolean {
  return (
    isFiniteVec3(state.target) &&
    Number.isFinite(state.radius) &&
    state.radius > 0 &&
    Number.isFinite(state.theta) &&
    Number.isFinite(state.phi)
  );
}
