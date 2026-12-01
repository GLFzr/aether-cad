import React from "react";
import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "./App";
import type { FetchLike } from "./api/backendClient";
import { useCadStore } from "./store/cadStore";
import { seedLiveWorkbenchStore, seedMockWorkbenchStore } from "./test/fixtures";

// jsdom has no WebGL context; the shell test only cares about the wiring, so the
// three.js viewport is stubbed out.
vi.mock("./components/Viewport3D", () => ({ Viewport3D: () => null }));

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

describe("App shell integration", () => {
  beforeEach(() => {
    seedMockWorkbenchStore();
  });

  it("shows the MOCK DATA badge and never touches the network in mock mode", () => {
    const fetchSpy = vi.fn<FetchLike>();
    vi.stubGlobal("fetch", fetchSpy);

    render(<App />);

    const badge = screen.getByTestId("mock-data-badge");
    expect(badge.textContent).toBe("MOCK DATA");
    expect(screen.getByText(/MOCK MODE/)).toBeTruthy();
    expect(screen.getByText(/AETHER-CAD L6/)).toBeTruthy();
    expect(fetchSpy).not.toHaveBeenCalled();
  });

  it("calls the real kernel client when mock mode is off", async () => {
    seedLiveWorkbenchStore();
    const fetchMock = vi.fn<FetchLike>(async () => healthResponse());
    vi.stubGlobal("fetch", fetchMock);

    await act(async () => {
      render(<App />);
    });

    expect(screen.queryByTestId("mock-data-badge")).toBeNull();
    await waitFor(() => expect(useCadStore.getState().backendStatus).toBe("live"));
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(fetchMock.mock.calls[0][0]).toBe("http://127.0.0.1:7878/api/health");
    expect(fetchMock.mock.calls[0][1]).toEqual({ method: "GET" });
    expect(screen.getByText(/LIVE KERNEL/)).toBeTruthy();
  });
});
