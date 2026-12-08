import React from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { ThemeProvider, useTheme } from "../../design/theme";

function Probe() {
  const { mode, resolved, setMode, toggle } = useTheme();
  return (
    <div>
      <span data-testid="mode">{mode}</span>
      <span data-testid="resolved">{resolved}</span>
      <button type="button" onClick={() => setMode("dark")}>
        dark
      </button>
      <button type="button" onClick={() => setMode("light")}>
        light
      </button>
      <button type="button" onClick={toggle}>
        toggle
      </button>
    </div>
  );
}

describe("ThemeProvider", () => {
  beforeEach(() => {
    window.localStorage.clear();
    delete document.documentElement.dataset.theme;
    delete document.documentElement.dataset.themeMode;
    document.documentElement.classList.remove("dark");
  });

  it("writes data-theme, the dark class and persists the choice", () => {
    render(
      <ThemeProvider storageKey="test.theme">
        <Probe />
      </ThemeProvider>
    );

    // jsdom has no matchMedia → system resolves to light
    expect(screen.getByTestId("mode").textContent).toBe("system");
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(document.documentElement.classList.contains("dark")).toBe(false);

    fireEvent.click(screen.getByRole("button", { name: "dark" }));
    expect(screen.getByTestId("resolved").textContent).toBe("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.dataset.themeMode).toBe("dark");
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(window.localStorage.getItem("test.theme")).toBe("dark");
  });

  it("restores the persisted mode on mount and toggles back to light", () => {
    window.localStorage.setItem("test.theme", "dark");
    render(
      <ThemeProvider storageKey="test.theme">
        <Probe />
      </ThemeProvider>
    );
    expect(screen.getByTestId("mode").textContent).toBe("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");

    fireEvent.click(screen.getByRole("button", { name: "toggle" }));
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("throws a clear error when useTheme is used without a provider", () => {
    const spy = () => render(<Probe />);
    expect(spy).toThrowError(/ThemeProvider/);
  });
});
