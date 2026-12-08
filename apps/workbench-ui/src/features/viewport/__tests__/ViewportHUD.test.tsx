/**
 * ViewportHUD tests: honest labels (line-frame wording, approximate section,
 * mesh warnings), display-style switching, stats read-out and tool hints.
 * The HUD is store-driven, so these tests are pure jsdom (no WebGL).
 */

import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useCadStore } from "../../../store/cadStore";
import { resetViewportStore, useViewportStore } from "../../../store/viewportStore";
import { ViewportHUD } from "../ViewportHUD";

describe("ViewportHUD", () => {
  beforeEach(() => {
    resetViewportStore();
    useCadStore.setState({ steps: [], activeStepIndex: 0 });
  });

  it("shows the view label, projection and tool hint", () => {
    render(<ViewportHUD />);
    expect(screen.getByTestId("viewport-view-label").textContent).toContain("等轴测");
    expect(screen.getByTestId("viewport-view-label").textContent).toContain("透视");
    expect(screen.getByTestId("viewport-tool-hint").textContent).toContain("选择");

    act(() => {
      useViewportStore.getState().setViewLabel("front");
      useViewportStore.getState().setTool("measure");
    });
    expect(screen.getByTestId("viewport-view-label").textContent).toContain("前视");
    const hint = screen.getByTestId("viewport-tool-hint");
    expect(hint.textContent).toContain("测量");
    expect(hint.getAttribute("data-tool")).toBe("measure");
  });

  it("dispatches display-style commands from the four-segment control", () => {
    const onCommand = vi.fn();
    render(<ViewportHUD onCommand={onCommand} />);
    const wireframe = screen.getByRole("radio", { name: /线框/ });
    fireEvent.click(wireframe);
    expect(onCommand).toHaveBeenCalledWith("display.wireframe");
    expect(screen.getByRole("radio", { name: /着色 \+ 边线/ })).toBeTruthy();
    expect(screen.getByRole("radio", { name: /半透明/ })).toBeTruthy();
  });

  it("states that the section is approximate and only shows its slider when enabled", () => {
    const { rerender } = render(<ViewportHUD />);
    expect(screen.queryByTestId("viewport-section-disclaimer")).toBeNull();

    act(() => {
      useViewportStore.getState().setSection({ enabled: true, axis: "z", value: 40 });
    });
    rerender(<ViewportHUD />);
    expect(screen.getByTestId("viewport-section-disclaimer").textContent).toContain("可视裁剪（近似）");
    expect(screen.getByTestId("viewport-section-panel")).toBeTruthy();
  });

  it("renders measured performance values and the step index", () => {
    act(() => {
      useViewportStore.getState().setStats({
        triangles: 3200,
        frameMs: 12.5,
        calls: 7,
        frames: 42,
        rendered: true,
      });
    });
    render(<ViewportHUD stepLabel="3/4" />);
    const stats = screen.getByTestId("viewport-stats");
    expect(stats.textContent).toContain("12.5 ms");
    expect(stats.textContent).toContain("3.2k tri");
    expect(stats.textContent).toContain("7 calls");
    expect(screen.getByTestId("viewport-step").textContent).toContain("3/4");
  });

  it("renders honest mesh warnings and the retry affordance", () => {
    act(() => {
      useViewportStore
        .getState()
        .setMeshWarnings(["二进制网格不可用 — 当前为 JSON 兜底", "旧「Class-A Zebra」开关已映射为「线框」"]);
    });
    const onRetry = vi.fn();
    render(<ViewportHUD showMeshRetry onRetryMesh={onRetry} />);
    expect(screen.getByTestId("viewport-warnings").textContent).toContain("JSON 兜底");
    expect(screen.getByTestId("viewport-warnings").textContent).toContain("线框");
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it("describes WebGL degradation instead of showing fake stats", () => {
    act(() => {
      useViewportStore.getState().setWebglAvailable(false);
    });
    render(<ViewportHUD />);
    expect(screen.getByTestId("viewport-stats").textContent).toContain("WebGL 不可用");
  });

  it("exposes the triad and the selection counters", () => {
    act(() => {
      useViewportStore.getState().setSelectionStats({ faces: 2, edges: 1 });
    });
    render(<ViewportHUD />);
    expect(screen.getByTestId("viewport-triad")).toBeTruthy();
    expect(screen.getByTestId("viewport-selection").textContent).toContain("2 面");
    expect(screen.getByTestId("viewport-selection").textContent).toContain("1 边");
  });
});
