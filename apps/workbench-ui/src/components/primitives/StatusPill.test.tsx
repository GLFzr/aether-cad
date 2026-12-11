import React from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { StatusPill } from "./StatusPill";
import type { StatusKind } from "../../design/contracts";

const STATES: Array<{ status: StatusKind; label: string; text: string }> = [
  { status: "live", label: "正常", text: "已建成 · 12 步" },
  { status: "degraded", label: "已降级", text: "已降级：R 2.4→2.0" },
  { status: "refused", label: "已拒绝", text: "半径超限，未修改模型" },
  { status: "unknown", label: "未结算", text: "内核未返回水密性" },
];

describe("StatusPill (four honest states)", () => {
  it.each(STATES)("renders $status with data-status, text and accessible label", ({ status, label, text }) => {
    render(<StatusPill status={status} text={text} />);
    const pill = screen.getByTestId("status-pill");
    expect(pill.getAttribute("data-status")).toBe(status);
    expect(pill.textContent).toContain(text);
    // The state word is announced through the accessible label (triple encoding).
    expect(pill.getAttribute("aria-label")).toContain(label);
    expect(pill.getAttribute("title")).toContain(label);
    expect(pill.getAttribute("role")).toBe("status");
  });

  it("never renders unknown as a success colour", () => {
    render(<StatusPill status="unknown" text="未结算" />);
    const pill = screen.getByTestId("status-pill");
    expect(pill.className).not.toContain("status-green");
    expect(pill.className).toContain("text-ink-3");
  });

  it("carries the degraded fallback in its accessible label", () => {
    render(<StatusPill status="degraded" text="已降级" detail="R 2.4→2.0 · 影响 2 个面" />);
    const pill = screen.getByTestId("status-pill");
    const label = pill.getAttribute("aria-label") ?? "";
    expect(label).toContain("已降级");
    expect(label).toContain("R 2.4→2.0");
    expect(pill.textContent).toContain("影响 2 个面");
  });

  it("uses distinct shapes per state (colour is not the only channel)", () => {
    const { container, rerender } = render(<StatusPill status="live" text="ok" />);
    const liveIcon = container.querySelector("svg")?.innerHTML ?? "";
    rerender(<StatusPill status="refused" text="no" />);
    const refusedIcon = container.querySelector("svg")?.innerHTML ?? "";
    expect(liveIcon.length).toBeGreaterThan(0);
    expect(refusedIcon.length).toBeGreaterThan(0);
    expect(liveIcon).not.toBe(refusedIcon);
  });

  it("is tall enough for its 16px status icon (W9 / A1-P3-A)", () => {
    // The h-* utilities resolve against the 2px spacing scale (--space-4 = 8px),
    // so the old `h-4` chip was 8px around a 16px icon and the ring cut it.
    const { container, rerender } = render(<StatusPill status="live" text="ok" compact />);
    const compactPill = screen.getByTestId("status-pill");
    expect(compactPill.className).toContain("h-control-xs");
    expect(compactPill.className).not.toMatch(/(^|\s)h-4(\s|$)/);
    expect(container.querySelector("svg")).not.toBeNull();

    rerender(<StatusPill status="live" text="ok" />);
    expect(screen.getByTestId("status-pill").className).toContain("h-control-sm");
  });
});
