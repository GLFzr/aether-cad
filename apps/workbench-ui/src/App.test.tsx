import React from "react";
import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "./App";
import { AppProviders } from "./components/AppProviders";
import type { FetchLike } from "./api/backendClient";
import { useCadStore } from "./store/cadStore";
import { resetUiStoreForTests } from "./store/uiStore";
import { resetPanelRegistry } from "./layout/panelApi";
import { seedLiveWorkbenchStore, seedMockWorkbenchStore } from "./test/fixtures";

// jsdom has no WebGL context; the shell test only cares about the wiring, so the
// three.js viewport is stubbed out (same seam the legacy test used).
vi.mock("./integration/WorkbenchViewport", () => ({ WorkbenchViewport: () => null }));

function healthResponse(): Response {
  return {
    ok: true,
    status: 200,
    headers: { get: () => "application/json" },
    json: async () => ({ status: "ok", kernel: "AETHER-KERNEL-L6" }),
    text: async () => "",
    arrayBuffer: async () => new ArrayBuffer(0),
  } as unknown as Response;
}

function renderApp() {
  return render(
    <AppProviders>
      <App />
    </AppProviders>
  );
}

describe("App shell integration", () => {
  beforeEach(() => {
    window.localStorage.clear();
    resetUiStoreForTests();
    resetPanelRegistry();
    document.documentElement.removeAttribute("data-density");
  });

  it("renders the industrial shell in mock mode and never touches the network", () => {
    seedMockWorkbenchStore();
    const fetchSpy = vi.fn<FetchLike>();
    vi.stubGlobal("fetch", fetchSpy);

    renderApp();

    // Shell regions (rewritten from the legacy copy assertions to stable test ids;
    // the legacy text assertions were: MOCK MODE, AETHER-CAD L6).
    for (const testId of [
      "app-shell",
      "appbar",
      "menubar",
      "commandbar",
      "statusbar",
      "left-dock",
      "right-dock",
      "viewport-region",
      "timeline-drawer",
      "status-backend",
      "status-steps",
      "status-unit",
      "status-coordinates",
      "status-selection",
      "status-watertight",
      "status-warnings",
      "status-message",
    ]) {
      expect(screen.getByTestId(testId), `missing ${testId}`).toBeTruthy();
    }

    // Honesty markers are preserved verbatim.
    const badge = screen.getByTestId("mock-data-badge");
    expect(badge.textContent).toBe("MOCK DATA");
    expect(screen.getByTestId("document-name").textContent).toContain("未命名.aether");
    // Mock mode must never present itself as a live/green backend.
    expect(screen.getByTestId("statusbar").getAttribute("data-backend-status")).toBe("mock");
    const mockPill = screen
      .getAllByTestId("status-pill")
      .find((pill) => pill.textContent?.includes("模拟数据"));
    expect(mockPill?.getAttribute("data-status")).toBe("unknown");

    expect(fetchSpy).not.toHaveBeenCalled();
  });

  it("calls the real kernel client exactly once when mock mode is off", async () => {
    seedLiveWorkbenchStore();
    const fetchMock = vi.fn<FetchLike>(async () => healthResponse());
    vi.stubGlobal("fetch", fetchMock);

    await act(async () => {
      renderApp();
    });

    expect(screen.queryByTestId("mock-data-badge")).toBeNull();
    await waitFor(() => expect(useCadStore.getState().backendStatus).toBe("live"));
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(fetchMock.mock.calls[0][0]).toBe("http://127.0.0.1:7878/api/health");
    expect(fetchMock.mock.calls[0][1]).toEqual({ method: "GET" });

    // Live state is reported through attributes instead of English copy.
    expect(screen.getByTestId("statusbar").getAttribute("data-backend-status")).toBe("live");
    const livePill = screen
      .getAllByTestId("status-pill")
      .find((pill) => pill.textContent?.includes("LIVE"));
    expect(livePill?.getAttribute("data-status")).toBe("live");
    expect(livePill?.textContent).toContain("127.0.0.1:7878");
    // Latency has no measured source: the placeholder must be an em dash.
    expect(screen.getByTestId("appbar-latency").textContent).toContain("—");
  });

  it("reports a failed health probe as degraded (never as 'refused' or 'live')", async () => {
    seedLiveWorkbenchStore();
    const fetchMock = vi.fn<FetchLike>(async () => {
      throw new Error("kernel unreachable");
    });
    vi.stubGlobal("fetch", fetchMock);

    await act(async () => {
      renderApp();
    });

    await waitFor(() => expect(useCadStore.getState().backendStatus).toBe("error"));
    const pill = screen
      .getAllByTestId("status-pill")
      .find((candidate) => candidate.getAttribute("data-status") === "degraded");
    expect(pill).toBeTruthy();
    // `refused` is a capability verdict, never a transport failure.
    expect(
      screen.getAllByTestId("status-pill").some((candidate) => candidate.getAttribute("data-status") === "refused")
    ).toBe(false);
    expect(screen.getByTestId("status-message").getAttribute("data-kind")).toBe("error");
  });

  it("without a command bus, ⌘K explains the G2 gap with a toast and stays offline", () => {
    seedMockWorkbenchStore();
    const fetchSpy = vi.fn<FetchLike>();
    vi.stubGlobal("fetch", fetchSpy);

    renderApp();

    act(() => {
      screen.getByTestId("command-palette-button").click();
    });

    expect(screen.getByTestId("toast-viewport").textContent).toContain("命令层将由 G2 接入");
    expect(fetchSpy).not.toHaveBeenCalled();
  });
});
