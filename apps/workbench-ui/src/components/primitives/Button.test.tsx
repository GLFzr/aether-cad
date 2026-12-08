import React from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { Button } from "./Button";
import { IconButton } from "./IconButton";
import { ToggleButton } from "./ToggleButton";
import { Box } from "lucide-react";

describe("Button / IconButton / ToggleButton", () => {
  it("renders a button with its variant and size markers", () => {
    render(
      <Button variant="primary" size="sm">
        确定
      </Button>
    );
    const button = screen.getByRole("button", { name: "确定" });
    expect(button.className).toContain("bg-accent");
    expect(button.className).toContain("h-control-sm");
    expect(button.getAttribute("type")).toBe("button");
  });

  it("disabled buttons cannot be activated", () => {
    const onClick = vi.fn();
    render(
      <Button disabled onClick={onClick}>
        删除
      </Button>
    );
    const button = screen.getByRole("button", { name: "删除" });
    expect(button).toHaveProperty("disabled", true);
    fireEvent.click(button);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("loading keeps the label accessible and sets aria-busy", () => {
    render(<Button loading>导出</Button>);
    const button = screen.getByRole("button");
    expect(button.getAttribute("aria-busy")).toBe("true");
    expect(button).toHaveProperty("disabled", true);
    // the label stays in the accessible tree even though the spinner replaces it
    expect(screen.getByText("导出").className).toContain("sr-only");
  });

  it("IconButton always exposes an aria-label", () => {
    render(<IconButton icon={Box} label="适配视图" />);
    const button = screen.getByRole("button", { name: "适配视图" });
    expect(button.getAttribute("aria-label")).toBe("适配视图");
    expect(button.getAttribute("title")).toBe("适配视图");
    expect(button.getAttribute("aria-label")?.length).toBeGreaterThan(0);
  });

  it("ToggleButton reports its pressed state and flips it", () => {
    const onPressedChange = vi.fn();
    render(
      <ToggleButton pressed label="剖切" onPressedChange={onPressedChange}>
        剖切
      </ToggleButton>
    );
    const button = screen.getByRole("button", { name: "剖切" });
    expect(button.getAttribute("aria-pressed")).toBe("true");
    expect(button.getAttribute("data-state")).toBe("on");
    fireEvent.click(button);
    expect(onPressedChange).toHaveBeenCalledWith(false);
  });
});
