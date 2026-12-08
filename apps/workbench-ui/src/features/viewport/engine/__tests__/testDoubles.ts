/**
 * WP-G3 test doubles.
 *
 * These are TEST-ONLY seams: production code always goes through
 * `createDefaultRendererFactory` / `browserFrameScheduler`. Nothing here changes
 * runtime behaviour (the engine accepts both through explicit options).
 */

import type { RenderMeshSource } from "../../../../lib/meshSource";
import type { FrameScheduler, RendererLike } from "../types";

/** Fake renderer that records lifecycle calls for the single-context probe. */
export interface FakeRenderer extends RendererLike {
  readonly canvas: HTMLCanvasElement;
  renderCalls: number;
  resizeCalls: Array<{ width: number; height: number }>;
  pixelRatios: number[];
  disposeCalls: number;
  info: { render: { calls: number; triangles: number } };
  localClippingEnabled: boolean;
}

/** Create a fake renderer (jsdom has no WebGL, but lifecycle is observable). */
export function createFakeRenderer(options: { triangles?: number; calls?: number } = {}): FakeRenderer {
  const canvas = document.createElement("canvas");
  const fake: FakeRenderer = {
    canvas,
    domElement: canvas,
    info: {
      render: {
        calls: options.calls ?? 3,
        triangles: options.triangles ?? 12,
      },
    },
    localClippingEnabled: false,
    renderCalls: 0,
    resizeCalls: [],
    pixelRatios: [],
    disposeCalls: 0,
    setPixelRatio(value: number): void {
      fake.pixelRatios.push(value);
    },
    setSize(width: number, height: number): void {
      fake.resizeCalls.push({ width, height });
    },
    render(): void {
      fake.renderCalls += 1;
    },
    dispose(): void {
      fake.disposeCalls += 1;
    },
  };
  return fake;
}

/** Deterministic frame scheduler. */
export interface ManualScheduler {
  readonly scheduler: FrameScheduler;
  /** Run up to `count` scheduled frames (16 ms apart); returns how many ran. */
  flush(count?: number): number;
  /** Frames waiting to run. */
  pending(): number;
  /** Cancel calls observed (dispose probe). */
  cancelledCount(): number;
  /** Current fake clock (ms). */
  time(): number;
}

/** Create a manual scheduler. */
export function createManualScheduler(startTime = 1000): ManualScheduler {
  let time = startTime;
  let nextId = 1;
  let cancelled = 0;
  const queue: Array<{ id: number; callback: (timeMs: number) => void }> = [];

  const scheduler: FrameScheduler = {
    request(callback: (timeMs: number) => void): number {
      const id = nextId;
      nextId += 1;
      queue.push({ id, callback });
      return id;
    },
    cancel(handle: number): void {
      cancelled += 1;
      const index = queue.findIndex((entry) => entry.id === handle);
      if (index >= 0) queue.splice(index, 1);
    },
  };

  return {
    scheduler,
    flush(count = 1): number {
      let ran = 0;
      for (let index = 0; index < count; index += 1) {
        const next = queue.shift();
        if (!next) break;
        time += 16;
        next.callback(time);
        ran += 1;
      }
      return ran;
    },
    pending(): number {
      return queue.length;
    },
    cancelledCount(): number {
      return cancelled;
    },
    time(): number {
      return time;
    },
  };
}

/** A 100×100 quad in the XY plane with two triangles, four edges and face ids. */
export function createQuadMeshSource(): RenderMeshSource {
  return {
    origin: "json",
    main: {
      positions: [-50, -50, 0, 50, -50, 0, 50, 50, 0, -50, 50, 0],
      normals: [0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1],
      indices: [0, 1, 2, 0, 2, 3],
      triangleFaceIds: [7, 9],
      edgePolylines: [
        -50, -50, 0, 50, -50, 0, 1,
        50, -50, 0, 50, 50, 0, 2,
        50, 50, 0, -50, 50, 0, 3,
        -50, 50, 0, -50, -50, 0, 4,
      ],
    },
    ghost: null,
  };
}

/** A tiny DOM container attached to the document (engine mount target). */
export function createContainer(): HTMLDivElement {
  const container = document.createElement("div");
  container.style.width = "400px";
  container.style.height = "300px";
  // jsdom returns zeroed rects; give the engine a real viewport size.
  container.getBoundingClientRect = () =>
    ({
      x: 0,
      y: 0,
      left: 0,
      top: 0,
      right: 400,
      bottom: 300,
      width: 400,
      height: 300,
      toJSON: () => ({}),
    }) as DOMRect;
  document.body.appendChild(container);
  return container;
}
