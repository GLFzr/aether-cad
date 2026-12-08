/**
 * Overlays tests: projection of measurement leaders/labels and anchor markers,
 * plus DOM cleanup on dispose.
 */

import * as THREE from "three";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { Overlays } from "../Overlays";

function makeCamera(): THREE.PerspectiveCamera {
  const camera = new THREE.PerspectiveCamera(42, 400 / 300, 0.1, 10000);
  camera.position.set(0, 0, 200);
  camera.up.set(0, 1, 0);
  camera.lookAt(0, 0, 0);
  camera.updateMatrixWorld(true);
  return camera;
}

describe("Overlays", () => {
  let host: HTMLDivElement;

  beforeEach(() => {
    host = document.createElement("div");
    document.body.appendChild(host);
  });

  afterEach(() => {
    document.body.innerHTML = "";
  });

  it("renders measurement lines and a labelled read-out", () => {
    const overlays = new Overlays(host);
    overlays.setMeasurements([
      {
        id: "m1",
        kind: "distance",
        points: [
          [-20, 0, 0],
          [20, 0, 0],
        ],
        label: "≈ 40.00 mm · 网格精度",
      },
    ]);
    overlays.update(makeCamera(), { width: 400, height: 300 });

    const label = host.querySelector('[data-testid="viewport-measurement-label"]');
    expect(label?.textContent).toBe("≈ 40.00 mm · 网格精度");
    expect((label as HTMLElement).style.left).toMatch(/px$/);

    const line = host.querySelector('line[data-measurement-id="m1"]');
    expect(line?.getAttribute("x1")).not.toBeNull();
    expect(line?.getAttribute("visibility")).toBe("visible");
    overlays.dispose();
  });

  it("renders anchor markers with their ids", () => {
    const overlays = new Overlays(host);
    overlays.setAnchors([
      { id: "@SpatialAnchor_01", label: "@SpatialAnchor_01", point: [0, 20, 0] },
    ]);
    overlays.update(makeCamera(), { width: 400, height: 300 });
    const marker = host.querySelector('[data-testid="viewport-anchor-marker"]');
    expect(marker).not.toBeNull();
    expect((marker as HTMLElement).title).toBe("@SpatialAnchor_01");
    overlays.dispose();
  });

  it("hides labels whose points are behind the camera", () => {
    const overlays = new Overlays(host);
    overlays.setMeasurements([
      { id: "behind", kind: "distance", points: [[0, 0, 1000], [0, 10, 1000]], label: "hidden" },
    ]);
    overlays.update(makeCamera(), { width: 400, height: 300 });
    const label = host.querySelector('[data-testid="viewport-measurement-label"]') as HTMLElement;
    expect(label.style.display).toBe("none");
    overlays.dispose();
  });

  it("removes every node on dispose and after clearing the measurement list", () => {
    const overlays = new Overlays(host);
    overlays.setMeasurements([
      { id: "m1", kind: "distance", points: [[0, 0, 0], [10, 0, 0]], label: "x" },
    ]);
    overlays.setMeasurements([]);
    expect(host.querySelectorAll('[data-testid="viewport-measurement-label"]')).toHaveLength(0);
    overlays.dispose();
    expect(host.querySelector("svg")).toBeNull();
    expect(host.querySelector('[data-testid="viewport-overlay-labels"]')).toBeNull();
  });
});
