import React from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { VirtualList } from "./VirtualList";

const ITEMS = Array.from({ length: 1000 }, (_, index) => ({ id: `row-${index}`, label: `Row ${index}` }));

describe("VirtualList", () => {
  it("renders only the visible window instead of all 1000 rows", () => {
    render(
      <VirtualList
        items={ITEMS}
        rowHeight={20}
        height={100}
        overscan={2}
        getKey={(item) => item.id}
        renderRow={(item) => <span>{item.label}</span>}
      />
    );

    const list = screen.getByTestId("virtual-list");
    const rendered = list.querySelectorAll("[data-virtual-row]");
    // 5 visible rows + 2 overscan on either side = 9, far below 1000.
    expect(rendered.length).toBe(9);
    expect(rendered.length).toBeLessThan(ITEMS.length / 10);
    expect(screen.getByText("Row 0")).toBeTruthy();
    expect(screen.queryByText("Row 500")).toBeNull();

    // aria-setsize describes the FULL list even though only a window exists.
    expect(list.getAttribute("role")).toBe("list");
    const first = list.querySelector('[data-virtual-row="0"]');
    expect(first?.getAttribute("aria-setsize")).toBe("1000");
    expect(first?.getAttribute("aria-posinset")).toBe("1");
  });

  it("moves the window when scrolled", () => {
    render(
      <VirtualList
        items={ITEMS}
        rowHeight={20}
        height={100}
        overscan={2}
        getKey={(item) => item.id}
        renderRow={(item) => <span>{item.label}</span>}
      />
    );

    const list = screen.getByTestId("virtual-list");
    fireEvent.scroll(list, { target: { scrollTop: 5000 } });

    expect(screen.getByText("Row 250")).toBeTruthy();
    expect(screen.queryByText("Row 0")).toBeNull();
    const rendered = list.querySelectorAll("[data-virtual-row]");
    expect(rendered.length).toBeLessThanOrEqual(10);
  });

  it("shows an empty state for an empty list", () => {
    render(
      <VirtualList
        items={[] as Array<{ id: string; label: string }>}
        rowHeight={20}
        height={100}
        getKey={(item) => item.id}
        renderRow={(item) => <span>{item.label}</span>}
        emptyState={<span>没有特征</span>}
      />
    );
    expect(screen.getByText("没有特征")).toBeTruthy();
  });
});
