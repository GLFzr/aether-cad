/**
 * Viewport3D React integration tests (jsdom, no WebGL).
 *
 * These verify the two behaviours WP-G3 is judged on:
 *  - jsdom / blocked GPU degrades to an honest placeholder instead of throwing,
 *  - the renderer is created exactly once per mount and disposed on unmount.
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useCadStore } from "../../../store/cadStore";
import { resetViewportStore, useViewportStore } from "../../../store/viewportStore";
import { resetSharedSceneManagerForTests } from "../engine/sharedSceneManager";
import type { ViewportEngine } from "../engine/ViewportEngine";
import { Viewport3D } from "../Viewport3D";
import { createFakeRenderer, createManualScheduler } from "../engine/__tests__/testDoubles";

describe("Viewport3D", () => {
  beforeEach(() => {
    resetViewportStore();
    resetSharedSceneManagerForTests();
    useCadStore.setState({
      steps: [],
      activeStepIndex: 0,
      meshLoading: false,
      meshLoadError: null,
      activeDecodedMesh: null,
      activeDecodedMeshStepIndex: null,
      selectedFaceIds: [],
      spatialAnchors: [],
    });
  });

  afterEach(() => {
    resetSharedSceneManagerForTests();
    vi.restoreAllMocks();
  });

  it("degrades honestly in jsdom (no WebGL) without throwing", () => {
    render(<Viewport3D />);
    const root = screen.getByTestId("viewport3d");
    expect(root.dataset.webgl).toBe("false");
    expect(screen.getByTestId("viewport-fallback")).toBeTruthy();
    expect(screen.getByTestId("viewport-hud")).toBeTruthy();
    expect(screen.getByTestId("viewport-empty")).toBeTruthy();
  });

  it("creates exactly one renderer per mount and disposes it on unmount", async () => {
    const renderer = createFakeRenderer();
    const factory = vi.fn(() => renderer);
    const manual = createManualScheduler();
    const view = render(
      <Viewport3D rendererFactory={factory} scheduler={manual.scheduler} />
    );

    await waitFor(() => {
      expect(factory).toHaveBeenCalledTimes(1);
    });
    expect(screen.getByTestId("viewport3d").dataset.webgl).toBe("true");
    expect(
      document.querySelector('[data-testid="viewport-canvas"]')
    ).toBeTruthy();

    // UI state changes must not recreate the context.
    await actWith(() => {
      useCadStore.getState().setHoveredFaceId(3);
      useCadStore.getState().toggleSelectedFaceId(7);
      useViewportStore.getState().setDisplayStyle("wireframe");
      useViewportStore.getState().toggleProjection();
      useViewportStore.getState().setSection({ enabled: true, value: 20 });
    });
    expect(factory).toHaveBeenCalledTimes(1);

    view.unmount();
    expect(renderer.disposeCalls).toBe(1);
    expect(document.querySelector('[data-testid="viewport-canvas"]')).toBeNull();
  });

  it("routes keyboard commands while focused (F fits, V toggles the ViewCube)", async () => {
    const renderer = createFakeRenderer();
    const manual = createManualScheduler();
    let engine: ViewportEngine | null = null;
    render(
      <Viewport3D
        rendererFactory={() => renderer}
        scheduler={manual.scheduler}
        onReady={(instance) => {
          engine = instance;
        }}
      />
    );
    await waitFor(() => expect(engine).not.toBeNull());
    const fitSpy = vi.spyOn(engine as unknown as ViewportEngine, "fit");
    const root = screen.getByTestId("viewport3d");

    fireEvent.keyDown(root, { key: "f" });
    expect(fitSpy).toHaveBeenCalledTimes(1);

    expect(screen.getByTestId("viewcube")).toBeTruthy();
    fireEvent.keyDown(root, { key: "v" });
    expect(screen.queryByTestId("viewcube")).toBeNull();

    // Ctrl/Meta chords belong to the global shortcut layer (G2), never to us.
    fireEvent.keyDown(root, { key: "f", ctrlKey: true });
    expect(fitSpy).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(root, { key: "Escape" });
  });

  it("opens the right-click context menu with real commands", async () => {
    const renderer = createFakeRenderer();
    const manual = createManualScheduler();
    let engine: ViewportEngine | null = null;
    render(
      <Viewport3D
        rendererFactory={() => renderer}
        scheduler={manual.scheduler}
        onReady={(instance) => {
          engine = instance;
        }}
      />
    );
    await waitFor(() => expect(engine).not.toBeNull());
    const canvas = document.querySelector('[data-testid="viewport-canvas"]') as HTMLCanvasElement;
    const fitSpy = vi.spyOn(engine as unknown as ViewportEngine, "fit");

    fireEvent.contextMenu(canvas, { clientX: 120, clientY: 90 });
    const menu = screen.getByTestId("viewport-context-menu");
    expect(menu).toBeTruthy();
    expect(menu.textContent).toContain("适配视图");
    expect(menu.textContent).toContain("可视裁剪（近似）");
    // W9 / A4 P1-2: the menu must escape the viewport's `overflow-hidden`
    // wrapper (it was clipped near the edges and covered by the command line).
    expect(menu.closest('[data-testid="viewport3d"]')).toBeNull();
    expect(menu.parentElement?.id).toBe("aether-overlay-root");
    // jsdom has no Tailwind stylesheet, so assert the utility that pins it to
    // the viewport instead of getComputedStyle.
    expect(menu.className).toMatch(/\bfixed\b/);

    const fitItem = screen.getByText("适配视图").closest("button");
    expect(fitItem).not.toBeNull();
    fireEvent.click(fitItem as HTMLButtonElement);
    expect(fitSpy).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId("viewport-context-menu")).toBeNull();
  });

  it("shows the loading state for an in-flight binary mesh", async () => {
    useCadStore.setState({ meshLoading: true });
    render(<Viewport3D />);
    await waitFor(() => expect(screen.getByTestId("mesh-loading")).toBeTruthy());
  });

  it("exposes the mesh-fallback retry when the binary fetch failed", async () => {
    useCadStore.setState({ meshLoadError: "HTTP 502" });
    render(<Viewport3D />);
    await waitFor(() => expect(screen.getByTestId("viewport-warnings")).toBeTruthy());
    expect(screen.getByTestId("viewport-hud").textContent).toContain("JSON 兜底");
    expect(screen.getByTestId("viewport-mesh-retry")).toBeTruthy();
  });
});

/** Await React act() for store mutations triggered from the test. */
async function actWith(mutate: () => void): Promise<void> {
  const { act } = await import("@testing-library/react");
  act(() => {
    mutate();
  });
}
