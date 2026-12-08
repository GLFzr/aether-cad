/**
 * ViewCube interaction tests: six faces + eight corners are real buttons, clicks
 * and Enter/Space align the view, and the active face is reflected.
 */

import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { STANDARD_VIEW_DIRECTIONS, directionToAngles } from "../../../lib/viewportMath";
import { ViewCube } from "../ViewCube";

const ISO = directionToAngles(STANDARD_VIEW_DIRECTIONS.iso);

describe("ViewCube", () => {
  it("renders six face buttons and eight corner buttons (6 + 8)", () => {
    render(<ViewCube theta={ISO.theta} phi={ISO.phi} onSelectView={vi.fn()} />);
    // The role query covers SVG `role="button"` elements; the tooltip title is
    // not a button, so the count is exactly 6 + 8.
    expect(screen.getAllByRole("button")).toHaveLength(14);
    for (const face of ["front", "back", "left", "right", "top", "bottom"]) {
      expect(screen.getByTestId(`viewcube-face-${face}`)).toBeTruthy();
    }
    expect(screen.getByTestId("viewcube-corner-front-right-top")).toBeTruthy();
    expect(screen.getByTestId("viewcube-corner-back-left-bottom")).toBeTruthy();
  });

  it("selects a standard view when a face is clicked", () => {
    const onSelectView = vi.fn();
    render(<ViewCube theta={ISO.theta} phi={ISO.phi} onSelectView={onSelectView} />);
    fireEvent.click(screen.getByTestId("viewcube-face-front"));
    expect(onSelectView).toHaveBeenCalledWith("front");
    fireEvent.click(screen.getByTestId("viewcube-face-top"));
    expect(onSelectView).toHaveBeenCalledWith("top");
  });

  it("selects a diagonal view when a corner is clicked", () => {
    const onSelectCorner = vi.fn();
    render(
      <ViewCube theta={ISO.theta} phi={ISO.phi} onSelectView={vi.fn()} onSelectCorner={onSelectCorner} />
    );
    fireEvent.click(screen.getByTestId("viewcube-corner-front-right-top"));
    expect(onSelectCorner).toHaveBeenCalledTimes(1);
    const [corner, direction] = onSelectCorner.mock.calls[0];
    expect(corner).toBe("front-right-top");
    expect(direction[0]).toBeGreaterThan(0);
    expect(direction[1]).toBeLessThan(0);
  });

  it("supports keyboard activation (Enter / Space) and accessible names", () => {
    const onSelectView = vi.fn();
    render(<ViewCube theta={ISO.theta} phi={ISO.phi} onSelectView={onSelectView} />);
    const topFace = screen.getByTestId("viewcube-face-top");
    // Every face/corner carries its own accessible name (G-8: icon-only
    // controls need names). SVG groups are checked via the attribute because
    // dom-accessibility-api does not compute names for SVG `g` in jsdom.
    expect(topFace.getAttribute("aria-label")).toBe("顶视（标准视图）");
    expect(screen.getByTestId("viewcube-corner-back-left-bottom").getAttribute("aria-label")).toBe(
      "后左下角视图"
    );

    fireEvent.keyDown(topFace, { key: "Enter" });
    expect(onSelectView).toHaveBeenCalledWith("top");
    fireEvent.keyDown(topFace, { key: " " });
    expect(onSelectView).toHaveBeenCalledTimes(2);
    expect(screen.getByTestId("viewcube").dataset.visibleFaces).toBe("3");
  });

  it("marks the active view face", () => {
    render(<ViewCube theta={ISO.theta} phi={ISO.phi} activeView="front" onSelectView={vi.fn()} />);
    const active = screen.getByTestId("viewcube-face-front").getAttribute("data-visible");
    expect(active).toBe("true");
  });
});
