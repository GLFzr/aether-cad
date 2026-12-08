import React from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Box } from "lucide-react";

import { Panel } from "./Panel";
import { IconButton } from "./IconButton";

describe("Panel", () => {
  it("renders exactly one title row with icon, title and right-side actions", () => {
    const onAction = vi.fn();
    render(
      <Panel
        title="属性检查器"
        icon={Box}
        actions={<IconButton icon={Box} label="更多" onClick={onAction} />}
      >
        <div>body</div>
      </Panel>
    );

    const headings = screen.getAllByRole("heading", { level: 2 });
    expect(headings).toHaveLength(1);
    expect(headings[0].textContent).toBe("属性检查器");

    const panel = screen.getByTestId("panel");
    expect(panel.getAttribute("aria-labelledby")).toBe(headings[0].id);
    expect(panel.getAttribute("data-material")).toBe("chrome");

    fireEvent.click(screen.getByRole("button", { name: "更多" }));
    expect(onAction).toHaveBeenCalledTimes(1);
  });

  it("collapses the body only through the labelled toggle", () => {
    render(
      <Panel title="设计历史" collapsible collapsed={false} onCollapsedChange={() => undefined}>
        <div>tree body</div>
      </Panel>
    );
    expect(screen.getByText("tree body")).toBeTruthy();
    const toggle = screen.getByRole("button", { name: "收起面板" });
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
  });

  it("does not render the body when collapsed", () => {
    render(
      <Panel title="设计历史" collapsible collapsed onCollapsedChange={() => undefined}>
        <div>tree body</div>
      </Panel>
    );
    expect(screen.queryByText("tree body")).toBeNull();
    expect(screen.getByRole("button", { name: "展开面板" }).getAttribute("aria-expanded")).toBe(
      "false"
    );
  });
});
