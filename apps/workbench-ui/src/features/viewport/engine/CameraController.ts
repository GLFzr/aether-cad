/**
 * AETHER-CAD · CameraController (WP-G3)
 * ============================================================================
 * Orbit / pan / cursor-anchored zoom / fit / standard views / perspective ⇄
 * orthographic — all of it plain three.js math, zero DOM, zero rendering.
 *
 * Guarantees the acceptance sheet checks:
 *  - **zoom is anchored at the cursor** (the world point under the pointer keeps
 *    its screen position; derivation in `lib/viewportMath.applyAnchoredZoom`),
 *  - standard views are exact basis alignments (tested as direction/up vectors),
 *  - transitions are 180 ms and collapse to instant under reduced-motion,
 *  - the whole camera state is serialisable/restorable (`CameraSnapshot`).
 *
 * The controller never renders and never schedules frames: callers drive
 * `update(now)` from the engine's single rAF loop.
 * ============================================================================
 */

import * as THREE from "three";
import {
  CAMERA_ANIMATION_MS,
  DEFAULT_FOV_DEG,
  DEFAULT_RADIUS,
  STANDARD_VIEW_DIRECTIONS,
  applyAnchoredZoom,
  cameraPositionOf,
  clampNumber,
  degToRad,
  directionToAngles,
  easeOutCubic,
  fitDistanceForSphere,
  isUsableSphericalState,
  lerpSphericalState,
  matchStandardView,
  orbitState,
  panState,
  sphericalBasis,
  sphericalDirection,
  type SphericalCameraState,
  type StandardView,
  type Vec3Tuple,
} from "../../../lib/viewportMath";
import type { ViewLabel, ViewportProjection } from "../types";
import { nowMs } from "./types";

/** Serializable numeric camera state (persist / restore across sessions). */
export interface CameraSnapshot {
  readonly version: 1;
  readonly projection: ViewportProjection;
  readonly view: ViewLabel;
  readonly state: SphericalCameraState;
}

/** Ambient camera info consumed by the HUD (view chip / ViewCube orientation). */
export interface CameraInfo {
  readonly projection: ViewportProjection;
  readonly view: ViewLabel;
  readonly theta: number;
  readonly phi: number;
  readonly radius: number;
  readonly target: Vec3Tuple;
  readonly aspect: number;
}

/** Options for {@link CameraController}. */
export interface CameraControllerOptions {
  readonly aspect?: number;
  readonly fovDeg?: number;
  readonly reducedMotion?: boolean;
  /** Clock injection for deterministic animation tests. */
  readonly now?: () => number;
  readonly minRadius?: number;
  readonly maxRadius?: number;
  readonly initialState?: SphericalCameraState;
  readonly initialProjection?: ViewportProjection;
}

/** What `fit()`/`setStandardView()` accept. */
export interface TransitionOptions {
  readonly animate?: boolean;
  /** Defaults to `CAMERA_ANIMATION_MS`; ignored when reduced motion is on. */
  readonly durationMs?: number;
}

interface RunningAnimation {
  from: SphericalCameraState;
  to: SphericalCameraState;
  start: number;
  duration: number;
}

/** Default orbit framing: isometric direction, target at the origin. */
function defaultSphericalState(): SphericalCameraState {
  const angles = directionToAngles(STANDARD_VIEW_DIRECTIONS.iso);
  return {
    target: [0, 0, 0],
    radius: DEFAULT_RADIUS,
    theta: angles.theta,
    phi: angles.phi,
  };
}

/** Perspective ⇄ orthographic orbit camera. */
export class CameraController {
  /** Perspective camera (also the default render camera). */
  readonly perspective: THREE.PerspectiveCamera;
  /** Orthographic camera (engineering views); same orbit state as perspective. */
  readonly orthographic: THREE.OrthographicCamera;
  /** Vertical field of view for both projections (ortho height derives from it). */
  readonly fovDeg: number;

  private spherical: SphericalCameraState;
  private projection: ViewportProjection;
  private aspect: number;
  private animation: RunningAnimation | null = null;
  private readonly reducedMotion: boolean;
  private readonly nowFn: () => number;
  private minRadius: number;
  private maxRadius: number;
  private readonly initialSnapshot: CameraSnapshot;

  constructor(options: CameraControllerOptions = {}) {
    this.fovDeg = options.fovDeg ?? DEFAULT_FOV_DEG;
    this.aspect = Math.max(options.aspect ?? 1, 1e-6);
    this.reducedMotion = options.reducedMotion ?? prefersReducedMotion();
    this.nowFn = options.now ?? nowMs;
    this.minRadius = options.minRadius ?? 0.01;
    this.maxRadius = options.maxRadius ?? 1_000_000;
    this.spherical = options.initialState
      ? sanitizeState(options.initialState, this.minRadius, this.maxRadius)
      : defaultSphericalState();
    this.projection = options.initialProjection ?? "perspective";

    this.perspective = new THREE.PerspectiveCamera(this.fovDeg, this.aspect, 0.1, 200000);
    this.orthographic = new THREE.OrthographicCamera(-1, 1, 1, -1, -10000, 10000);
    this.applyCameras();

    this.initialSnapshot = this.serialize("iso");
  }

  /* ======================================================================
   * State access
   * ==================================================================== */

  /** The active projection's camera. */
  get camera(): THREE.PerspectiveCamera | THREE.OrthographicCamera {
    return this.projection === "orthographic" ? this.orthographic : this.perspective;
  }

  /** Current projection mode. */
  getProjection(): ViewportProjection {
    return this.projection;
  }

  /** Copy of the current spherical state. */
  getSphericalState(): SphericalCameraState {
    return cloneState(this.spherical);
  }

  /** Current aspect ratio. */
  getAspect(): number {
    return this.aspect;
  }

  /** True while a transition is running. */
  get isAnimating(): boolean {
    return this.animation !== null;
  }

  /* ======================================================================
   * Projection + resize
   * ==================================================================== */

  /** Update the aspect ratio (container resize). */
  setAspect(aspect: number): void {
    const next = Math.max(Number.isFinite(aspect) ? aspect : 1, 1e-6);
    if (Math.abs(next - this.aspect) < 1e-9) return;
    this.aspect = next;
    this.applyCameras();
  }

  /** Switch projection without moving the orbit state. */
  setProjection(projection: ViewportProjection): void {
    if (projection === this.projection) return;
    this.projection = projection;
    this.applyCameras();
  }

  /** Toggle perspective/orthographic and return the new mode. */
  toggleProjection(): ViewportProjection {
    this.setProjection(this.projection === "perspective" ? "orthographic" : "perspective");
    return this.projection;
  }

  /* ======================================================================
   * Navigation
   * ==================================================================== */

  /** Orbit by pointer deltas (px). */
  orbitBy(dxPixels: number, dyPixels: number): void {
    this.animation = null;
    this.spherical = orbitState(this.spherical, dxPixels, dyPixels);
    this.applyCameras();
  }

  /** Pan by pointer deltas (px) at the current target depth. */
  panBy(dxPixels: number, dyPixels: number, viewportHeight: number): void {
    this.animation = null;
    this.spherical = panState(this.spherical, dxPixels, dyPixels, this.fovDeg, viewportHeight);
    this.applyCameras();
  }

  /** Centre-anchored zoom. */
  zoomBy(factor: number): void {
    this.animation = null;
    this.spherical = applyAnchoredZoom(
      this.spherical,
      this.spherical.target,
      factor,
      this.minRadius,
      this.maxRadius
    );
    this.applyCameras();
  }

  /**
   * World point under an NDC cursor position on the plane through the current
   * target (the zoom anchor). `null` when the ray is degenerate.
   */
  computeAnchorAtNdc(ndc: { x: number; y: number }): Vec3Tuple | null {
    this.camera.updateMatrixWorld(true);
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(new THREE.Vector2(ndc.x, ndc.y), this.camera);
    const basis = sphericalBasis(this.spherical.theta, this.spherical.phi);
    const plane = new THREE.Plane().setFromNormalAndCoplanarPoint(
      new THREE.Vector3(basis.forward[0], basis.forward[1], basis.forward[2]),
      new THREE.Vector3(...this.spherical.target)
    );
    const hit = raycaster.ray.intersectPlane(plane, new THREE.Vector3());
    if (!hit) return null;
    return [hit.x, hit.y, hit.z];
  }

  /**
   * Cursor-anchored zoom. `factor < 1` zooms in.
   * Returns the world anchor that was kept fixed (null → target fallback).
   */
  zoomAtNdc(ndc: { x: number; y: number }, factor: number): Vec3Tuple | null {
    const anchor = this.computeAnchorAtNdc(ndc);
    this.animation = null;
    this.spherical = applyAnchoredZoom(
      this.spherical,
      anchor ?? this.spherical.target,
      factor,
      this.minRadius,
      this.maxRadius
    );
    this.applyCameras();
    return anchor;
  }

  /* ======================================================================
   * Framing
   * ==================================================================== */

  /** Fit a world-space bounding box (perspective and orthographic). */
  fit(box: THREE.Box3, options: TransitionOptions = {}): void {
    if (box.isEmpty()) {
      this.reset(options);
      return;
    }
    const sphere = box.getBoundingSphere(new THREE.Sphere());
    if (!Number.isFinite(sphere.radius) || sphere.radius <= 1e-6) {
      this.reset(options);
      return;
    }
    const distance = fitDistanceForSphere(sphere.radius, this.fovDeg, this.aspect);
    this.minRadius = Math.max(sphere.radius * 0.02, 1e-4);
    this.maxRadius = Math.max(sphere.radius * 2000, 100);
    const next: SphericalCameraState = {
      target: [sphere.center.x, sphere.center.y, sphere.center.z],
      radius: clampNumber(distance, this.minRadius, this.maxRadius),
      theta: this.spherical.theta,
      phi: this.spherical.phi,
    };
    this.transitionTo(next, options);
  }

  /** Reset to the default framing (no model). */
  reset(options: TransitionOptions = {}): void {
    this.transitionTo(defaultSphericalState(), options);
  }

  /** Align to one of the seven standard views. */
  setStandardView(view: StandardView, options: TransitionOptions = {}): void {
    const angles = directionToAngles(STANDARD_VIEW_DIRECTIONS[view]);
    // The pole views have no mathematically defined azimuth; pick −90° so the
    // camera up vector is +Y (top) / −Y (bottom), i.e. the CAD convention.
    const theta = view === "top" || view === "bottom" ? -Math.PI / 2 : angles.theta;
    this.transitionTo({ ...this.spherical, theta, phi: angles.phi }, options);
  }

  /** Align to an arbitrary direction (ViewCube corners). */
  setViewDirection(direction: Vec3Tuple, options: TransitionOptions = {}): void {
    const length = Math.hypot(direction[0], direction[1], direction[2]);
    if (!Number.isFinite(length) || length < 1e-9) return;
    const angles = directionToAngles(direction);
    this.transitionTo({ ...this.spherical, theta: angles.theta, phi: angles.phi }, options);
  }

  /**
   * Animate to a target state.
   * Reduced motion (or `animate: false`) applies the state immediately.
   */
  transitionTo(next: SphericalCameraState, options: TransitionOptions = {}): void {
    const target = sanitizeState(next, this.minRadius, this.maxRadius);
    const duration = options.durationMs ?? CAMERA_ANIMATION_MS;
    if (options.animate === false || this.reducedMotion || duration <= 0) {
      this.animation = null;
      this.spherical = target;
      this.applyCameras();
      return;
    }
    this.animation = {
      from: cloneState(this.spherical),
      to: target,
      start: this.nowFn(),
      duration,
    };
  }

  /** Advance a running transition. Returns true while more frames are needed. */
  update(now: number): boolean {
    const animation = this.animation;
    if (!animation) return false;
    const elapsed = now - animation.start;
    const progress = animation.duration <= 0 ? 1 : clampNumber(elapsed / animation.duration, 0, 1);
    if (progress >= 1) {
      this.spherical = animation.to;
      this.animation = null;
      this.applyCameras();
      return false;
    }
    this.spherical = lerpSphericalState(animation.from, animation.to, easeOutCubic(progress));
    this.applyCameras();
    return true;
  }

  /** Cancel the current transition, keeping the current pose. */
  cancelAnimation(): void {
    this.animation = null;
  }

  /* ======================================================================
   * Serialisation
   * ==================================================================== */

  /** Serializable snapshot (see {@link CameraSnapshot}). */
  serialize(view: ViewLabel = this.sphericalViewLabel()): CameraSnapshot {
    return {
      version: 1,
      projection: this.projection,
      view,
      state: cloneState(this.spherical),
    };
  }

  /** Restore a snapshot; invalid input falls back to the initial framing. */
  restore(snapshot: CameraSnapshot | null | undefined): void {
    if (!snapshot || snapshot.version !== 1 || !isUsableSphericalState(snapshot.state)) {
      this.animation = null;
      this.spherical = cloneState(this.initialSnapshot.state);
      this.projection = this.initialSnapshot.projection;
      this.applyCameras();
      return;
    }
    this.animation = null;
    this.projection = snapshot.projection === "orthographic" ? "orthographic" : "perspective";
    this.spherical = sanitizeState(snapshot.state, this.minRadius, this.maxRadius);
    this.applyCameras();
  }

  /* ======================================================================
   * Diagnostics
   * ==================================================================== */

  /** Camera info for the HUD (view chip + ViewCube orientation). */
  getCameraInfo(): CameraInfo {
    return {
      projection: this.projection,
      view: this.sphericalViewLabel(),
      theta: this.spherical.theta,
      phi: this.spherical.phi,
      radius: this.spherical.radius,
      target: [...this.spherical.target] as Vec3Tuple,
      aspect: this.aspect,
    };
  }

  /** Unit direction from target to camera (exact basis for tests). */
  getViewDirection(): Vec3Tuple {
    return sphericalDirection(this.spherical.theta, this.spherical.phi);
  }

  /** Camera up vector for the current orientation (exact basis for tests). */
  getCameraUp(): Vec3Tuple {
    return sphericalBasis(this.spherical.theta, this.spherical.phi).up;
  }

  /** Camera world position (exact basis for tests). */
  getCameraPosition(): Vec3Tuple {
    return cameraPositionOf(this.spherical);
  }

  /* ======================================================================
   * Internals
   * ==================================================================== */

  /**
   * View label derived from the orientation, not from history: after a free
   * orbit the honest answer is "custom"; corner views also report "custom"
   * until the orientation exactly matches one of the seven standard views.
   */
  private sphericalViewLabel(): ViewLabel {
    return matchStandardView(this.spherical.theta, this.spherical.phi) ?? "custom";
  }

  private applyCameras(): void {
    const state = this.spherical;
    const position = new THREE.Vector3(...cameraPositionOf(state));
    const target = new THREE.Vector3(...state.target);
    const basis = sphericalBasis(state.theta, state.phi);
    const up = new THREE.Vector3(basis.up[0], basis.up[1], basis.up[2]);

    const perspective = this.perspective;
    perspective.fov = this.fovDeg;
    perspective.aspect = this.aspect;
    perspective.near = 0.1;
    perspective.far = 200000;
    perspective.position.copy(position);
    perspective.up.copy(up);
    perspective.lookAt(target);
    perspective.updateProjectionMatrix();
    perspective.updateMatrixWorld(true);

    const halfHeight = Math.max(state.radius * Math.tan(degToRad(this.fovDeg) / 2), 1e-4);
    const halfWidth = Math.max(halfHeight * this.aspect, 1e-4);
    const orthographic = this.orthographic;
    orthographic.left = -halfWidth;
    orthographic.right = halfWidth;
    orthographic.top = halfHeight;
    orthographic.bottom = -halfHeight;
    orthographic.near = -Math.max(state.radius * 20, 1000);
    orthographic.far = Math.max(state.radius * 20, 1000);
    orthographic.position.copy(position);
    orthographic.up.copy(up);
    orthographic.lookAt(target);
    orthographic.updateProjectionMatrix();
    orthographic.updateMatrixWorld(true);
  }
}

/* ==========================================================================
 * Helpers
 * ========================================================================== */

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  try {
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  } catch {
    return false;
  }
}

function cloneState(state: SphericalCameraState): SphericalCameraState {
  return {
    target: [state.target[0], state.target[1], state.target[2]],
    radius: state.radius,
    theta: state.theta,
    phi: state.phi,
  };
}

function sanitizeState(
  state: SphericalCameraState,
  minRadius: number,
  maxRadius: number
): SphericalCameraState {
  return {
    target: [
      Number.isFinite(state.target[0]) ? state.target[0] : 0,
      Number.isFinite(state.target[1]) ? state.target[1] : 0,
      Number.isFinite(state.target[2]) ? state.target[2] : 0,
    ],
    radius: clampNumber(state.radius, minRadius, maxRadius),
    theta: Number.isFinite(state.theta) ? state.theta : 0,
    phi: clampNumber(Number.isFinite(state.phi) ? state.phi : Math.PI / 2, 0, Math.PI),
  };
}
