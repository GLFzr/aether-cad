/**
 * CameraController unit tests: standard-view bases, cursor-anchored zoom,
 * fit, projection switching, serialisation and reduced-motion transitions.
 */

import * as THREE from "three";
import { describe, expect, it } from "vitest";
import {
  CAMERA_ANIMATION_MS,
  DEFAULT_RADIUS,
  STANDARD_VIEWS,
  STANDARD_VIEW_DIRECTIONS,
  projectToScreen,
  type Vec3Tuple,
} from "../../../../lib/viewportMath";
import { CameraController } from "../CameraController";

const SIZE = { width: 800, height: 600 };

function dot(a: Vec3Tuple, b: Vec3Tuple): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

describe("CameraController", () => {
  it("aligns every standard view to the exact Z-up basis (direction + up)", () => {
    const controller = new CameraController({ aspect: SIZE.width / SIZE.height, reducedMotion: true });
    for (const view of STANDARD_VIEWS) {
      controller.setStandardView(view, { animate: false });
      const direction = controller.getViewDirection();
      const expected = STANDARD_VIEW_DIRECTIONS[view];
      expect(dot(direction, expected)).toBeGreaterThan(1 - 1e-6);
    }

    controller.setStandardView("front", { animate: false });
    expect(controller.getCameraUp()[2]).toBeCloseTo(1, 6);
    controller.setStandardView("top", { animate: false });
    expect(controller.getCameraUp()[1]).toBeCloseTo(1, 6);
    controller.setStandardView("bottom", { animate: false });
    expect(controller.getCameraUp()[1]).toBeCloseTo(-1, 6);
  });

  it("fits a bounding box with padding and keeps every corner inside the frustum", () => {
    const controller = new CameraController({ aspect: SIZE.width / SIZE.height, reducedMotion: true });
    const box = new THREE.Box3(new THREE.Vector3(-50, -20, 0), new THREE.Vector3(50, 20, 40));
    controller.fit(box, { animate: false });

    const info = controller.getCameraInfo();
    expect(info.target[0]).toBeCloseTo(0, 6);
    expect(info.target[1]).toBeCloseTo(0, 6);
    expect(info.target[2]).toBeCloseTo(20, 6);

    const camera = controller.camera;
    camera.updateMatrixWorld(true);
    for (let x = 0; x < 2; x += 1) {
      for (let y = 0; y < 2; y += 1) {
        for (let z = 0; z < 2; z += 1) {
          const corner = new THREE.Vector3(x ? 50 : -50, y ? 20 : -20, z ? 40 : 0);
          const ndc = corner.clone().project(camera);
          expect(Math.abs(ndc.x)).toBeLessThanOrEqual(1);
          expect(Math.abs(ndc.y)).toBeLessThanOrEqual(1);
        }
      }
    }
  });

  it("zooms with the cursor anchor: the point under the pointer keeps its screen position", () => {
    const controller = new CameraController({
      aspect: SIZE.width / SIZE.height,
      reducedMotion: true,
    });
    const ndc = { x: 0.42, y: 0.28 };
    const anchor = controller.computeAnchorAtNdc(ndc);
    expect(anchor).not.toBeNull();

    const before = projectToScreen(anchor as Vec3Tuple, controller.camera, SIZE.width, SIZE.height);
    const radiusBefore = controller.getSphericalState().radius;
    controller.zoomAtNdc(ndc, 0.5);

    const after = projectToScreen(anchor as Vec3Tuple, controller.camera, SIZE.width, SIZE.height);
    expect(after.x).toBeCloseTo(before.x, 4);
    expect(after.y).toBeCloseTo(before.y, 4);
    expect(controller.getSphericalState().radius).toBeCloseTo(radiusBefore * 0.5, 6);
  });

  it("switches projection without losing the orbit state", () => {
    const controller = new CameraController({ aspect: 1.5, reducedMotion: true });
    controller.orbitBy(40, -15);
    const before = controller.getSphericalState();
    expect(controller.toggleProjection()).toBe("orthographic");
    expect(controller.camera).toBe(controller.orthographic);
    expect(controller.getSphericalState().radius).toBeCloseTo(before.radius, 9);
    expect(controller.getSphericalState().theta).toBeCloseTo(before.theta, 9);
    expect(controller.toggleProjection()).toBe("perspective");
    expect(controller.camera).toBe(controller.perspective);
  });

  it("pans the target in the screen plane without changing the radius", () => {
    const controller = new CameraController({ aspect: 1.5, reducedMotion: true });
    controller.setStandardView("front", { animate: false });
    const before = controller.getSphericalState();
    controller.panBy(40, 20, SIZE.height);
    const after = controller.getSphericalState();
    expect(after.radius).toBeCloseTo(before.radius, 9);
    expect(after.target).not.toEqual(before.target);
    // Front view looks along +Y: horizontal pan moves X, vertical pan moves Z.
    expect(Math.abs(after.target[0] - before.target[0])).toBeGreaterThan(1);
    expect(Math.abs(after.target[2] - before.target[2])).toBeGreaterThan(1);
  });

  it("serialises and restores the full camera state", () => {
    const controller = new CameraController({ aspect: 1.5, reducedMotion: true });
    controller.orbitBy(35, 12);
    controller.zoomBy(0.8);
    controller.setProjection("orthographic");
    const snapshot = controller.serialize();
    expect(snapshot.version).toBe(1);

    const restored = new CameraController({ aspect: 1.5, reducedMotion: true });
    restored.restore(snapshot);
    expect(restored.getProjection()).toBe("orthographic");
    const state = restored.getSphericalState();
    expect(state.radius).toBeCloseTo(controller.getSphericalState().radius, 9);
    expect(state.theta).toBeCloseTo(controller.getSphericalState().theta, 9);
    expect(state.phi).toBeCloseTo(controller.getSphericalState().phi, 9);
    expect(state.target[0]).toBeCloseTo(controller.getSphericalState().target[0], 9);
  });

  it("falls back to the default framing when a snapshot is invalid", () => {
    const controller = new CameraController({ aspect: 1, reducedMotion: true });
    controller.restore({ version: 1, projection: "perspective", view: "iso", state: {
      target: [Number.NaN, 0, 0],
      radius: -5,
      theta: 0,
      phi: 0,
    } });
    expect(controller.getSphericalState().radius).toBeCloseTo(DEFAULT_RADIUS, 9);
    expect(Number.isFinite(controller.getSphericalState().target[0])).toBe(true);
  });

  it("animates standard views for exactly CAMERA_ANIMATION_MS", () => {
    let now = 5000;
    const controller = new CameraController({
      aspect: 1,
      reducedMotion: false,
      now: () => now,
    });
    controller.setStandardView("top", { animate: true });
    expect(controller.isAnimating).toBe(true);
    expect(controller.update(now)).toBe(true);

    now = 5000 + CAMERA_ANIMATION_MS / 2;
    expect(controller.update(now)).toBe(true);
    expect(controller.getViewDirection()[2]).toBeGreaterThan(0.5);

    now = 5000 + CAMERA_ANIMATION_MS;
    expect(controller.update(now)).toBe(false);
    expect(controller.getViewDirection()[2]).toBeCloseTo(1, 6);
    expect(controller.isAnimating).toBe(false);
  });

  it("applies transitions instantly under prefers-reduced-motion", () => {
    const controller = new CameraController({ aspect: 1, reducedMotion: true });
    controller.setStandardView("front", { animate: true });
    expect(controller.isAnimating).toBe(false);
    expect(controller.getViewDirection()[1]).toBeCloseTo(-1, 6);
    expect(controller.update(1)).toBe(false);
  });

  it("reports the view label from the actual orientation, not from history", () => {
    const controller = new CameraController({ aspect: 1, reducedMotion: true });
    controller.setStandardView("right", { animate: false });
    expect(controller.getCameraInfo().view).toBe("right");
    controller.orbitBy(30, 10);
    expect(controller.getCameraInfo().view).toBe("custom");
  });
});
