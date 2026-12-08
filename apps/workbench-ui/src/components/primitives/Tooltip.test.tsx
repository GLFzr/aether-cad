import React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Tooltip } from "./Tooltip";

describe("Tooltip", () => {
  it("wires aria-describedby to the tooltip node and shows it on focus", async () => {
    render(
      <Tooltip content="圆角" shortcut="R" delayMs={0}>
        <button type="button">圆角工具</button>
      </Tooltip>
    );

    const button = screen.getByRole("button", { name: "圆角工具" });
    const tooltip = screen.getByRole("tooltip", { hidden: true });
    expect(button.getAttribute("aria-describedby")).toContain(tooltip.id);
    expect(button.getAttribute("aria-keyshortcuts")).toBe("R");
    expect(tooltip.hasAttribute("hidden")).toBe(true);

    fireEvent.focus(button);
    await waitFor(() => expect(screen.getByRole("tooltip")).toBeTruthy());
    expect(screen.getByRole("tooltip").textContent).toContain("圆角");
    expect(screen.getByRole("tooltip").textContent).toContain("R");

    fireEvent.blur(button);
    await waitFor(() => expect(screen.queryByRole("tooltip")).toBeNull());
  });

  it("is not announced when disabled", () => {
    render(
      <Tooltip content="禁用原因" disabled delayMs={0}>
        <button type="button">导出</button>
      </Tooltip>
    );
    const button = screen.getByRole("button", { name: "导出" });
    fireEvent.focus(button);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
