/**
 * AETHER-CAD · SceneManager (WP-G3)
 * ============================================================================
 * Owns the **single** WebGL renderer / scene / rAF loop of the application.
 *
 * Hard rules implemented here (plan §5.1 #1, G-6):
 *  - `rendererFactory` is called exactly **once** per manager instance; nothing
 *    in hover/selection/style/theme/resize paths may create a renderer.
 *  - on-demand rendering: frames are only scheduled by `invalidate()`; a static
 *    scene costs zero frames (no idle rAF spin).
 *  - `ResizeObserver` + `setPixelRatio(min(devicePixelRatio, 2))`.
 *  - `dispose()` releases geometry/material resources left in the scene, the
 *    renderer, the observer and the pending frame — and is idempotent.
 *  - WebGL absence (jsdom, blocked GPU) degrades instead of throwing: the scene
 *    graph still exists, `webglAvailable` is false and no frame loop runs.
 *
 * Colours come from `design/tokens.ts` (three.js needs numbers, not CSS vars).
 * ============================================================================
 */

import * as THREE from "three";
import { palette, viewportColors, type ThemeName } from "../../../design/tokens";
import { clampNumber } from "../../../lib/viewportMath";
import {
  browserFrameScheduler,
  createDefaultRendererFactory,
  nowMs,
  type FrameListener,
  type FrameScheduler,
  type RendererFactory,
  type RendererLike,
  type SceneSize,
} from "./types";
import type { ViewportStats } from "../types";

/** Engine-side nominal camera used when no external camera is attached. */
const NOMINAL_FOV_DEG = 42;

/** Options for {@link SceneManager}. */
export interface SceneManagerOptions {
  /** Container the canvas is appended to (optional: tests may attach later). */
  readonly container?: HTMLElement | null;
  /** Injection seam; defaults to a real `THREE.WebGLRenderer`. */
  readonly rendererFactory?: RendererFactory;
  /** Injection seam; defaults to `requestAnimationFrame`. */
  readonly scheduler?: FrameScheduler;
  readonly theme?: ThemeName;
}

/** The single renderer + scene + frame loop. */
export class SceneManager {
  /** The one scene every viewport object lives in. */
  readonly scene = new THREE.Scene();
  /** Fallback camera used when no `CameraController` is wired (tests). */
  readonly defaultCamera = new THREE.PerspectiveCamera(
    NOMINAL_FOV_DEG,
    1,
    0.1,
    100000
  );

  /** Camera used for the next render (the engine assigns its controller camera). */
  camera: THREE.Camera = this.defaultCamera;

  /** Null when WebGL could not be created (jsdom / disabled GPU). */
  renderer: RendererLike | null = null;

  /** Number of real `webglcontextlost` events observed (acceptance probe). */
  contextLostCount = 0;

  /** Frames rendered since attach (0 when headless). */
  framesRendered = 0;

  /** Milliseconds spent inside the last frame (listeners + render). */
  lastFrameMs = 0;

  /** Human-readable reason WebGL is unavailable (feed the honest HUD). */
  rendererErrorMessage: string | null = null;

  private readonly rendererFactory: RendererFactory;
  private readonly scheduler: FrameScheduler;
  private theme: ThemeName;
  private container: HTMLElement | null = null;
  private size: SceneSize = { width: 1, height: 1 };
  private frameHandle: number | null = null;
  private disposed = false;
  private rendererAttempted = false;
  private resizeObserver: ResizeObserver | null = null;
  private windowResizeHandler: (() => void) | null = null;
  private canvas: HTMLCanvasElement | null = null;
  private readonly frameListeners = new Set<FrameListener>();
  private readonly resizeListeners = new Set<(size: SceneSize) => void>();

  private grid: THREE.GridHelper | null = null;
  private axes: THREE.LineSegments | null = null;
  private lights: THREE.Light[] = [];

  constructor(options: SceneManagerOptions = {}) {
    this.rendererFactory = options.rendererFactory ?? createDefaultRendererFactory;
    this.scheduler = options.scheduler ?? browserFrameScheduler;
    this.theme = options.theme ?? "dark";

    this.scene.background = new THREE.Color(viewportColors(this.theme).background);
    this.buildSceneInfrastructure(this.theme);

    this.defaultCamera.position.set(0, -400, 300);
    this.defaultCamera.lookAt(0, 0, 0);
    this.defaultCamera.updateMatrixWorld(true);

    if (options.container) {
      this.attach(options.container);
    }
  }

  /** True when a renderer exists (a fake one counts). */
  get webglAvailable(): boolean {
    return this.renderer !== null;
  }

  /** True once `dispose()` has run. */
  get isDisposed(): boolean {
    return this.disposed;
  }

  /** Pending frame-handle count (0 = idle loop). Exposed for tests. */
  get pendingFrame(): boolean {
    return this.frameHandle !== null;
  }

  /* ======================================================================
   * Lifecycle
   * ==================================================================== */

  /** Attach the manager to a DOM container (creates the renderer once). */
  attach(container: HTMLElement): void {
    if (this.disposed) return;
    this.container = container;
    if (!this.renderer && !this.rendererAttempted) {
      this.tryCreateRenderer();
    }
    this.installCanvas();
    this.installResizeHandling();
    this.syncSizeFromContainer();
    this.invalidate();
  }

  /** Detach from the DOM without disposing (used by the shared-manager host). */
  detach(): void {
    this.teardownResizeHandling();
    if (this.canvas?.parentElement) {
      this.canvas.parentElement.removeChild(this.canvas);
    }
    this.container = null;
  }

  /** Release every GPU/DOM resource this manager created. Idempotent. */
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;

    if (this.frameHandle !== null) {
      this.scheduler.cancel(this.frameHandle);
      this.frameHandle = null;
    }
    this.teardownResizeHandling();
    this.frameListeners.clear();
    this.resizeListeners.clear();

    if (this.canvas) {
      this.canvas.removeEventListener("webglcontextlost", this.handleContextLost as EventListener);
      this.canvas.removeEventListener(
        "webglcontextrestored",
        this.handleContextRestored as EventListener
      );
      if (this.canvas.parentElement) this.canvas.parentElement.removeChild(this.canvas);
      this.canvas = null;
    }

    this.disposeSceneResources();
    if (this.renderer) {
      this.renderer.dispose();
      this.renderer = null;
    }
    this.container = null;
  }

  /* ======================================================================
   * Sizing / DPR
   * ==================================================================== */

  /** Container size in CSS pixels. */
  getSize(): SceneSize {
    return this.size;
  }

  /**
   * Capped device pixel ratio: `min(devicePixelRatio, 2)` (plan §5.1 #1).
   * Values below 1 are clamped to 1 (no blurry down-sampling).
   */
  pixelRatio(): number {
    const raw =
      typeof window !== "undefined" && typeof window.devicePixelRatio === "number"
        ? window.devicePixelRatio
        : 1;
    return clampNumber(raw, 1, 2);
  }

  /**
   * Apply a new viewport size: renderer drawing buffer, nominal camera aspect,
   * and every resize listener. Public so tests can resize deterministically.
   */
  handleResize(width: number, height: number): void {
    if (this.disposed) return;
    const nextWidth = Math.max(1, Math.round(width));
    const nextHeight = Math.max(1, Math.round(height));
    if (nextWidth === this.size.width && nextHeight === this.size.height) return;

    this.size = { width: nextWidth, height: nextHeight };
    if (this.renderer) {
      this.renderer.setPixelRatio(this.pixelRatio());
      this.renderer.setSize(nextWidth, nextHeight, false);
    }
    this.defaultCamera.aspect = nextWidth / nextHeight;
    this.defaultCamera.updateProjectionMatrix();
    for (const listener of this.resizeListeners) {
      try {
        listener(this.size);
      } catch (error) {
        console.error("[SceneManager] resize listener failed", error);
      }
    }
    this.invalidate();
  }

  /** Subscribe to size changes (the camera controller updates aspect here). */
  addResizeListener(listener: (size: SceneSize) => void): () => void {
    this.resizeListeners.add(listener);
    return () => {
      this.resizeListeners.delete(listener);
    };
  }

  /* ======================================================================
   * Frame loop (on-demand)
   * ==================================================================== */

  /** Schedule one frame. Repeated calls coalesce into a single rAF. */
  invalidate(): void {
    if (this.disposed || !this.renderer) return;
    this.schedule();
  }

  /** Subscribe a per-frame callback; returning `true` requests another frame. */
  addFrameListener(listener: FrameListener): () => void {
    this.frameListeners.add(listener);
    return () => {
      this.frameListeners.delete(listener);
    };
  }

  /** Run one frame synchronously (test/lifecycle helper). */
  runFrameNow(timeMs: number = nowMs()): void {
    this.executeFrame(timeMs);
  }

  /** Stats snapshot consumed by the HUD sampler. */
  getStats(): ViewportStats {
    const renderInfo = this.renderer?.info?.render;
    return {
      triangles: renderInfo?.triangles ?? 0,
      frameMs: this.lastFrameMs,
      calls: renderInfo?.calls ?? 0,
      frames: this.framesRendered,
      rendered: this.webglAvailable && this.framesRendered > 0,
    };
  }

  /* ======================================================================
   * Scene infrastructure (grid / axes / lights / theme)
   * ==================================================================== */

  /** Switch theme: background, grid, axes and light colours follow the tokens. */
  setTheme(theme: ThemeName): void {
    if (theme === this.theme) return;
    this.theme = theme;
    if (this.scene.background instanceof THREE.Color) {
      this.scene.background.setHex(viewportColors(theme).background);
    }
    this.rebuildGrid();
    this.rebuildAxes();
    this.updateLightColors();
    this.invalidate();
  }

  /** Toggle the ground grid (`G`). */
  setGridVisible(visible: boolean): void {
    if (this.grid) this.grid.visible = visible;
    this.invalidate();
  }

  /** Grid visibility (for tests). */
  get gridVisible(): boolean {
    return this.grid?.visible ?? false;
  }

  /** The grid object (exposed for tests / future helpers). */
  get gridObject(): THREE.GridHelper | null {
    return this.grid;
  }

  /* ======================================================================
   * Internals
   * ==================================================================== */

  private tryCreateRenderer(): void {
    this.rendererAttempted = true;
    try {
      const renderer = this.rendererFactory();
      this.renderer = renderer;
      renderer.setPixelRatio(this.pixelRatio());
      renderer.setSize(this.size.width, this.size.height, false);
      renderer.localClippingEnabled = true;
      this.canvas = renderer.domElement;
      this.installContextCapture(this.canvas);
    } catch (error) {
      this.renderer = null;
      this.rendererErrorMessage = error instanceof Error ? error.message : String(error);
    }
  }

  private installCanvas(): void {
    if (!this.container || !this.canvas) return;
    const canvas = this.canvas;
    canvas.style.display = "block";
    canvas.style.width = "100%";
    canvas.style.height = "100%";
    canvas.style.touchAction = "none";
    canvas.setAttribute("data-testid", "viewport-canvas");
    if (canvas.parentElement !== this.container) {
      this.container.appendChild(canvas);
    }
  }

  private installContextCapture(canvas: HTMLCanvasElement): void {
    canvas.addEventListener("webglcontextlost", this.handleContextLost as EventListener, false);
    canvas.addEventListener("webglcontextrestored", this.handleContextRestored, false);
  }

  private handleContextLost = (event: Event): void => {
    this.contextLostCount += 1;
    if (event.cancelable) event.preventDefault();
  };

  private handleContextRestored = (): void => {
    this.invalidate();
  };

  private installResizeHandling(): void {
    if (!this.container) return;
    if (typeof ResizeObserver !== "undefined") {
      if (!this.resizeObserver) {
        this.resizeObserver = new ResizeObserver(() => this.syncSizeFromContainer());
      }
      this.resizeObserver.observe(this.container);
      return;
    }
    if (!this.windowResizeHandler && typeof window !== "undefined") {
      this.windowResizeHandler = () => this.syncSizeFromContainer();
      window.addEventListener("resize", this.windowResizeHandler);
    }
  }

  private teardownResizeHandling(): void {
    this.resizeObserver?.disconnect();
    this.resizeObserver = null;
    if (this.windowResizeHandler && typeof window !== "undefined") {
      window.removeEventListener("resize", this.windowResizeHandler);
    }
    this.windowResizeHandler = null;
  }

  private syncSizeFromContainer(): void {
    if (!this.container) return;
    const rect = this.container.getBoundingClientRect();
    const width = Math.floor(rect.width || this.container.clientWidth || 0);
    const height = Math.floor(rect.height || this.container.clientHeight || 0);
    if (width <= 0 || height <= 0) return;
    this.handleResize(width, height);
  }

  private schedule(): void {
    if (this.frameHandle !== null || this.disposed) return;
    this.frameHandle = this.scheduler.request(this.handleFrame);
  }

  private handleFrame = (timeMs: number): void => {
    this.frameHandle = null;
    this.executeFrame(timeMs);
  };

  private executeFrame(timeMs: number): void {
    if (this.disposed) return;
    const started = nowMs();
    let wantsMore = false;
    for (const listener of Array.from(this.frameListeners)) {
      try {
        if (listener(timeMs) === true) wantsMore = true;
      } catch (error) {
        console.error("[SceneManager] frame listener failed", error);
      }
    }
    if (this.renderer) {
      this.renderer.render(this.scene, this.camera);
      this.framesRendered += 1;
    }
    this.lastFrameMs = nowMs() - started;
    if (wantsMore) this.schedule();
  }

  private buildSceneInfrastructure(theme: ThemeName): void {
    const colors = viewportColors(theme);
    this.grid = new THREE.GridHelper(300, 30, colors.gridMajor, colors.grid);
    this.grid.rotation.x = Math.PI / 2;
    this.grid.name = "viewport-grid";
    this.scene.add(this.grid);

    this.axes = this.createAxes(theme);
    this.scene.add(this.axes);

    const white = new THREE.Color(palette[theme].semantic.accentFg);
    const key = new THREE.DirectionalLight(white, 2.4);
    key.position.set(120, -100, 200);
    const fill = new THREE.DirectionalLight(white, 0.7);
    fill.position.set(-160, 140, 60);
    const ambient = new THREE.AmbientLight(white, 1.5);
    this.lights = [key, fill, ambient];
    for (const light of this.lights) this.scene.add(light);
  }

  private createAxes(theme: ThemeName): THREE.LineSegments {
    const status = palette[theme].status;
    const colors = [
      new THREE.Color(status.red),
      new THREE.Color(status.green),
      new THREE.Color(palette[theme].semantic.accent),
    ];
    const length = 65;
    const positions = new Float32Array([
      0, 0, 0, length, 0, 0,
      0, 0, 0, 0, length, 0,
      0, 0, 0, 0, 0, length,
    ]);
    const colorValues = new Float32Array(18);
    for (let axis = 0; axis < 3; axis += 1) {
      const color = colors[axis];
      const offset = axis * 6;
      for (let vertex = 0; vertex < 2; vertex += 1) {
        colorValues[offset + vertex * 3] = color.r;
        colorValues[offset + vertex * 3 + 1] = color.g;
        colorValues[offset + vertex * 3 + 2] = color.b;
      }
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    geometry.setAttribute("color", new THREE.BufferAttribute(colorValues, 3));
    const material = new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: 0.9 });
    const axes = new THREE.LineSegments(geometry, material);
    axes.name = "viewport-axes";
    return axes;
  }

  private rebuildGrid(): void {
    if (!this.grid) return;
    const visible = this.grid.visible;
    this.scene.remove(this.grid);
    disposeObjectResources(this.grid);
    const colors = viewportColors(this.theme);
    this.grid = new THREE.GridHelper(300, 30, colors.gridMajor, colors.grid);
    this.grid.rotation.x = Math.PI / 2;
    this.grid.name = "viewport-grid";
    this.grid.visible = visible;
    this.scene.add(this.grid);
  }

  private rebuildAxes(): void {
    if (!this.axes) return;
    this.scene.remove(this.axes);
    disposeObjectResources(this.axes);
    this.axes = this.createAxes(this.theme);
    this.scene.add(this.axes);
  }

  private updateLightColors(): void {
    const white = new THREE.Color(palette[this.theme].semantic.accentFg);
    for (const light of this.lights) {
      if ("color" in light) light.color.copy(white);
    }
  }

  private disposeSceneResources(): void {
    const disposables: THREE.Object3D[] = [];
    this.scene.traverse((object) => {
      disposables.push(object);
    });
    for (const object of disposables) {
      disposeObjectResources(object);
    }
    this.scene.clear();
    this.grid = null;
    this.axes = null;
    this.lights = [];
  }
}

/* ==========================================================================
 * Resource helpers
 * ========================================================================== */

interface DisposableMaterial {
  dispose(): void;
}

/** Dispose a geometry + its material(s) exactly once. */
function disposeObjectResources(object: THREE.Object3D): void {
  const candidate = object as unknown as {
    geometry?: { dispose(): void };
    material?: DisposableMaterial | DisposableMaterial[];
  };
  candidate.geometry?.dispose();
  const material = candidate.material;
  if (Array.isArray(material)) {
    for (const entry of material) entry.dispose();
  } else {
    material?.dispose();
  }
}
