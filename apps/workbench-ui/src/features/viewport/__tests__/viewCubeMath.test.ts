/**
 * ViewCube projection math tests (pure): face polygons, visibility, corner
 * directions and triad axis projection.
 */

import { describe, expect, it } from "vitest";
import { STANDARD_VIEW_DIRECTIONS, directionToAngles } from "../../../lib/viewportMath";
import { cornerLabelZh, projectAxisDirections, projectViewCube } from "../viewCubeMath";

const ISO = directionToAngles(STANDARD_VIEW_DIRECTIONS.iso);

describe("viewCubeMath", () => {
  it("projects all six faces with four corners each", () => {
    const projection = projectViewCube(ISO.theta, ISO.phi, 96);
    expect(projection.faces).toHaveLength(6);
    for (const face of projection.faces) {
      expect(face.polygon).toHaveLength(4);
      expect(face.label.length).toBeGreaterThan(0);
      expect(Number.isFinite(face.labelPoint[0])).toBe(true);
    }
  });

  it("shows exactly three faces from an isometric viewpoint", () => {
    const projection = projectViewCube(ISO.theta, ISO.phi, 96);
    const visible = projection.faces.filter((face) => face.visible).map((face) => face.id);
    expect(visible).toHaveLength(3);
    expect(visible.sort()).toEqual(["front", "right", "top"]);
  });

  it("draws far faces before near faces (painter's order)", () => {
    const projection = projectViewCube(ISO.theta, ISO.phi, 96);
    for (let index = 1; index < projection.faces.length; index += 1) {
      expect(projection.faces[index].depth).toBeGreaterThanOrEqual(
        projection.faces[index - 1].depth
      );
    }
  });

  it("exposes eight corner handles with camera directions and Chinese labels", () => {
    const projection = projectViewCube(ISO.theta, ISO.phi, 96);
    expect(projection.corners).toHaveLength(8);
    const frontRightTop = projection.corners.find((corner) => corner.id === "front-right-top");
    expect(frontRightTop?.label).toBe("前右上");
    expect(frontRightTop?.direction[0]).toBeGreaterThan(0);
    expect(frontRightTop?.direction[1]).toBeLessThan(0);
    expect(projection.corners.filter((corner) => corner.visible)).toHaveLength(4);
  });

  it("maps corner ids to Chinese labels", () => {
    expect(cornerLabelZh("back-left-bottom")).toBe("后左下");
    expect(cornerLabelZh("front-right-top")).toBe("前右上");
  });

  it("projects the triad axes as screen offsets (never longer than the arrow length)", () => {
    const axes = projectAxisDirections(ISO.theta, ISO.phi, 14);
    expect(axes).toHaveLength(3);
    for (const axis of axes) {
      const length = Math.hypot(axis.x, axis.y);
      expect(length).toBeGreaterThan(0);
      expect(length).toBeLessThanOrEqual(14 + 1e-6);
    }
    const ids = axes.map((axis) => axis.axis).join("");
    expect(ids).toBe("xyz");
  });
});
