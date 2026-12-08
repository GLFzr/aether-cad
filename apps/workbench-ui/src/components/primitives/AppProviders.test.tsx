import React from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AppProviders, ErrorBoundary } from "../AppProviders";

let shouldThrow = true;

function Boom() {
  if (shouldThrow) throw new Error("kaboom");
  return <div>recovered content</div>;
}

describe("AppProviders / ErrorBoundary", () => {
  beforeEach(() => {
    shouldThrow = true;
    window.localStorage.clear();
    // React logs the caught error; keep the test output clean.
    vi.spyOn(console, "error").mockImplementation(() => undefined);
  });

  afterEach(() => {
    shouldThrow = false;
    vi.restoreAllMocks();
  });

  it("catches a render error, shows ErrorState and can recover without a white screen", () => {
    render(
      <AppProviders>
        <Boom />
      </AppProviders>
    );

    const fallback = screen.getByTestId("error-boundary-fallback");
    expect(fallback).toBeTruthy();
    const errorState = screen.getByTestId("error-state");
    expect(errorState.getAttribute("role")).toBe("alert");
    expect(errorState.textContent).toContain("kaboom");

    // Providers are still active around the fallback.
    expect(document.documentElement.dataset.theme).toBe("light");

    shouldThrow = false;
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(screen.getByText("recovered content")).toBeTruthy();
    expect(screen.queryByTestId("error-boundary-fallback")).toBeNull();
  });

  it("supports a custom fallback", () => {
    render(
      <ErrorBoundary fallback={(error) => <div>custom: {error.message}</div>}>
        <Boom />
      </ErrorBoundary>
    );
    expect(screen.getByText("custom: kaboom")).toBeTruthy();
  });

  it("mounts theme, toast and i18n infrastructure around the app", () => {
    shouldThrow = false;
    render(
      <AppProviders>
        <div>app</div>
      </AppProviders>
    );
    expect(screen.getByText("app")).toBeTruthy();
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(document.documentElement.lang).toBe("zh-CN");
  });
});
