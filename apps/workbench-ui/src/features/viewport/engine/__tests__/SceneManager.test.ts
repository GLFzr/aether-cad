/**
 * SceneManager lifecycle tests (the "single context / no idle spin / dispose"
 * acceptance evidence for WP-G3, criterion G-6).
 */

import * as THREE from "three";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { viewportColors } from "../../../../design/tokens";
import { SceneManager } from "../SceneManager";
import { createContainer, createFakeRenderer, createManualScheduler } from "./testDoubles";

describe("SceneManager", () => {
  let container: HTMLDivElement;

  beforeEach(() => {
    container = createContainer();
  });

  afterEach(() => {
    document.body.innerHTML = "";
  });

  function setup() {
    const renderer = createFakeRenderer({ triangles: 1234, calls: 5 });
    const factory = vi.fn(() => renderer);
    const manual = createManualScheduler();
    const manager = new SceneManager({
      container,
      rendererFactory: factory,
      scheduler: manual.scheduler,
      theme: "dark",
    });
    return { manager, renderer, factory, manual };
  }

  it("creates exactly one renderer, appends its canvas and reports WebGL availability", () => {
    const { manager, factory } = setup();
    expect(factory).toHaveBeenCalledTimes(1);
    expect(manager.webglAvailable).toBe(true);
    expect(container.querySelector("canvas")).toBeTruthy();
    expect(manager.contextLostCount).toBe(0);
    manager.dispose();
  });

  it("renders only when invalidated — a static scene costs no frames", () => {
    const { manager, renderer, manual } = setup();
    expect(manual.pending()).toBe(1); // one frame requested on attach
    manual.flush(1);
    expect(renderer.renderCalls).toBe(1);
    expect(manual.pending()).toBe(0);

    // Three empty flushes must not render anything.
    manual.flush(3);
    expect(renderer.renderCalls).toBe(1);

    manager.invalidate();
    manual.flush(1);
    expect(renderer.renderCalls).toBe(2);
    manager.dispose();
  });

  it("keeps scheduling only while a frame listener asks for more", () => {
    const { manager, renderer, manual } = setup();
    let more = true;
    manager.addFrameListener(() => {
      const wants = more;
      more = false;
      return wants;
    });
    manager.invalidate();
    manual.flush(1);
    expect(manual.pending()).toBe(1);
    manual.flush(1);
    expect(manual.pending()).toBe(0);
    expect(renderer.renderCalls).toBe(2);
    manager.dispose();
  });

  it("applies min(devicePixelRatio, 2) and resizes camera + renderer", () => {
    const original = window.devicePixelRatio;
    Object.defineProperty(window, "devicePixelRatio", { configurable: true, value: 3 });
    const { manager, renderer } = setup();
    expect(manager.pixelRatio()).toBe(2);
    expect(renderer.pixelRatios[0]).toBe(2);

    manager.handleResize(800, 600);
    expect(manager.getSize()).toEqual({ width: 800, height: 600 });
    expect(renderer.resizeCalls.at(-1)).toEqual({ width: 800, height: 600 });
    expect(manager.defaultCamera.aspect).toBeCloseTo(800 / 600, 5);
    manager.dispose();
    Object.defineProperty(window, "devicePixelRatio", { configurable: true, value: original });
  });

  it("counts webglcontextlost events", () => {
    const { manager, renderer } = setup();
    renderer.canvas.dispatchEvent(new Event("webglcontextlost", { cancelable: true }));
    renderer.canvas.dispatchEvent(new Event("webglcontextlost", { cancelable: true }));
    expect(manager.contextLostCount).toBe(2);
    manager.dispose();
  });

  it("disposes exactly once and cancels a pending frame", () => {
    const { manager, renderer, manual } = setup();
    manager.invalidate();
    manager.dispose();
    expect(renderer.disposeCalls).toBe(1);
    expect(manual.cancelledCount()).toBeGreaterThanOrEqual(1);
    expect(manager.pendingFrame).toBe(false);
    expect(container.querySelector("canvas")).toBeNull();

    manager.dispose();
    expect(renderer.disposeCalls).toBe(1);
  });

  it("can be created and destroyed repeatedly without leaking the canvas", () => {
    const first = setup();
    first.manager.dispose();
    expect(first.renderer.disposeCalls).toBe(1);

    const second = setup();
    expect(second.factory).toHaveBeenCalledTimes(1);
    expect(container.querySelector("canvas")).toBeTruthy();
    second.manager.dispose();
    expect(second.renderer.disposeCalls).toBe(1);
    expect(container.querySelector("canvas")).toBeNull();
  });

  it("switches theme colours from the design tokens without recreating the renderer", () => {
    const { manager, factory, renderer } = setup();
    const background = manager.scene.background as THREE.Color;
    expect(background.getHex()).toBe(viewportColors("dark").background);

    manager.setTheme("light");
    expect((manager.scene.background as THREE.Color).getHex()).toBe(
      viewportColors("light").background
    );
    expect(manager.gridVisible).toBe(true);
    manager.setGridVisible(false);
    expect(manager.gridVisible).toBe(false);

    expect(factory).toHaveBeenCalledTimes(1);
    expect(renderer.disposeCalls).toBe(0);
    manager.dispose();
  });

  it("degrades gracefully when the renderer factory throws (jsdom / blocked GPU)", () => {
    const manual = createManualScheduler();
    const manager = new SceneManager({
      container,
      rendererFactory: () => {
        throw new Error("WebGL is unavailable in this environment.");
      },
      scheduler: manual.scheduler,
    });
    expect(manager.webglAvailable).toBe(false);
    expect(manager.renderer).toBeNull();
    expect(manager.rendererErrorMessage).toContain("WebGL");
    manager.invalidate(); // no renderer → no scheduled frame
    expect(manual.pending()).toBe(0);
    manager.dispose();
  });
});
