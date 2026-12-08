/**
 * AETHER-CAD · Engine environment contracts (WP-G3)
 * ============================================================================
 * The engine depends on *interfaces*, not on three.js's `WebGLRenderer`
 * constructor: `RendererFactory` is the single seam through which a renderer is
 * created. Production injects three.js; tests inject a fake and then assert the
 * hard acceptance rule of WP-G3:
 *
 *     hover / selection / style / resize  ⇒  RendererFactory calls stay at 1
 *
 * The same seam is what makes jsdom (no WebGL) a first-class supported
 * environment instead of a crash.
 * ============================================================================
 */

import * as THREE from "three";

/**
 * Minimal renderer surface the engine uses.
 * `WebGLRenderer` satisfies it structurally; a test double can be 20 lines.
 */
export interface RendererLike {
  readonly domElement: HTMLCanvasElement;
  /** Draw stats (optional: a fake renderer may omit them). */
  info?: { render: { calls: number; triangles: number } };
  /** three.js turns clipping on per renderer, not per material. */
  localClippingEnabled: boolean;
  setPixelRatio(value: number): void;
  setSize(width: number, height: number, updateStyle?: boolean): void;
  render(scene: THREE.Object3D, camera: THREE.Camera): void;
  dispose(): void;
}

/** The only way the engine may obtain a renderer (injectable for tests). */
export type RendererFactory = () => RendererLike;

/** Viewport container size in CSS pixels. */
export interface SceneSize {
  readonly width: number;
  readonly height: number;
}

/**
 * Scheduler seam: defaults to `requestAnimationFrame`.
 * Tests inject a manual scheduler so frame timing is deterministic.
 */
export interface FrameScheduler {
  request(callback: (timeMs: number) => void): number;
  cancel(handle: number): void;
}

/** Callback run once per scheduled frame. Returning `true` requests another. */
export type FrameListener = (timeMs: number) => boolean | void;

/** High-resolution clock (ms). */
export function nowMs(): number {
  if (typeof performance !== "undefined" && typeof performance.now === "function") {
    return performance.now();
  }
  return Date.now();
}

/** rAF-backed scheduler; falls back to a 16 ms timer when rAF is absent. */
export const browserFrameScheduler: FrameScheduler = {
  request(callback: (timeMs: number) => void): number {
    if (typeof requestAnimationFrame === "function") {
      return requestAnimationFrame(callback);
    }
    return setTimeout(() => callback(nowMs()), 16) as unknown as number;
  },
  cancel(handle: number): void {
    if (typeof cancelAnimationFrame === "function") {
      cancelAnimationFrame(handle);
      return;
    }
    clearTimeout(handle as unknown as ReturnType<typeof setTimeout>);
  },
};

/**
 * Default production renderer factory.
 *
 * `WebGLRenderingContext` absence is the cheap pre-flight (jsdom has no WebGL at
 * all); real browsers that refuse a context are still handled by the caller's
 * try/catch. Throwing here is expected and is what triggers the honest
 * "WebGL 不可用" degraded viewport.
 */
export function createDefaultRendererFactory(): RendererLike {
  const hasWebGL =
    typeof WebGLRenderingContext !== "undefined" || typeof WebGL2RenderingContext !== "undefined";
  if (!hasWebGL) {
    throw new Error("WebGL is unavailable in this environment.");
  }
  return new THREE.WebGLRenderer({
    antialias: true,
    alpha: false,
    powerPreference: "high-performance",
  });
}
