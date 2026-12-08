import React, { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { SegmentedControl } from "./SegmentedControl";
import { Select } from "./Select";
import { Tabs, TabPanel } from "./Tabs";
import { SplitPane } from "./SplitPane";

const VIEW_OPTIONS = [
  { value: "shaded", label: "着色" },
  { value: "wireframe", label: "线框" },
  { value: "hidden", label: "隐藏线" },
] as const;

describe("SegmentedControl", () => {
  it("exposes radiogroup semantics and selects by click", () => {
    const onChange = vi.fn();
    render(
      <SegmentedControl
        options={VIEW_OPTIONS}
        value="shaded"
        onChange={onChange}
        ariaLabel="显示样式"
      />
    );
    const group = screen.getByRole("radiogroup", { name: "显示样式" });
    expect(group).toBeTruthy();
    expect(screen.getAllByRole("radio")).toHaveLength(3);
    expect(screen.getByRole("radio", { name: "着色" }).getAttribute("aria-checked")).toBe("true");

    fireEvent.click(screen.getByRole("radio", { name: "线框" }));
    expect(onChange).toHaveBeenCalledWith("wireframe");
  });

  it("supports arrow-key selection with a roving tabindex", () => {
    const onChange = vi.fn();
    render(
      <SegmentedControl
        options={VIEW_OPTIONS}
        value="shaded"
        onChange={onChange}
        ariaLabel="显示样式"
      />
    );
    expect(screen.getByRole("radio", { name: "着色" }).tabIndex).toBe(0);
    expect(screen.getByRole("radio", { name: "线框" }).tabIndex).toBe(-1);

    fireEvent.keyDown(screen.getByRole("radiogroup"), { key: "ArrowRight" });
    expect(onChange).toHaveBeenCalledWith("wireframe");
  });
});

describe("Select", () => {
  function Harness() {
    const [value, setValue] = useState<"a" | "b">("a");
    return (
      <Select
        label="水密状态"
        value={value}
        onChange={(next) => setValue(next)}
        options={[
          { value: "a", label: "水密" },
          { value: "b", label: "非水密" },
        ]}
      />
    );
  }

  it("opens with the keyboard, moves active option and selects with Enter", () => {
    render(<Harness />);
    const trigger = screen.getByRole("combobox", { name: "水密状态" });
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
    expect(trigger.textContent).toContain("水密");

    fireEvent.keyDown(trigger, { key: "ArrowDown" });
    expect(trigger.getAttribute("aria-expanded")).toBe("true");
    const listbox = screen.getByRole("listbox");
    expect(listbox).toBeTruthy();
    expect(trigger.getAttribute("aria-activedescendant")).toBeTruthy();

    fireEvent.keyDown(trigger, { key: "ArrowDown" });
    fireEvent.keyDown(trigger, { key: "Enter" });
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
    expect(trigger.textContent).toContain("非水密");
  });

  it("closes on Escape and keeps the previous value", () => {
    render(<Harness />);
    const trigger = screen.getByRole("combobox");
    fireEvent.keyDown(trigger, { key: "ArrowDown" });
    expect(screen.getByRole("listbox")).toBeTruthy();
    fireEvent.keyDown(trigger, { key: "Escape" });
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(trigger.textContent).toContain("水密");
  });
});

describe("Tabs", () => {
  it("exposes tablist/tab semantics and moves selection with the arrow keys", () => {
    const onChange = vi.fn();
    render(
      <Tabs
        idBase="demo"
        items={[
          { id: "modelling", label: "建模" },
          { id: "delivery", label: "交付" },
        ]}
        value="modelling"
        onChange={onChange}
        ariaLabel="工作阶段"
      />
    );
    expect(screen.getByRole("tablist", { name: "工作阶段" })).toBeTruthy();
    const active = screen.getByRole("tab", { name: "建模" });
    expect(active.getAttribute("aria-selected")).toBe("true");
    expect(active.getAttribute("aria-controls")).toBe("demo-panel-modelling");
    expect(active.tabIndex).toBe(0);
    expect(screen.getByRole("tab", { name: "交付" }).tabIndex).toBe(-1);

    fireEvent.keyDown(screen.getByRole("tablist"), { key: "ArrowRight" });
    expect(onChange).toHaveBeenCalledWith("delivery");
  });

  it("hides inactive panels and labels the active one by its tab", () => {
    render(
      <>
        <Tabs
          idBase="demo"
          items={[
            { id: "a", label: "A" },
            { id: "b", label: "B" },
          ]}
          value="a"
          onChange={() => undefined}
          ariaLabel="示例"
        />
        <TabPanel idBase="demo" id="a" activeId="a">
          panel A
        </TabPanel>
        <TabPanel idBase="demo" id="b" activeId="a">
          panel B
        </TabPanel>
      </>
    );
    const visiblePanels = screen.getAllByRole("tabpanel");
    expect(visiblePanels).toHaveLength(1);
    expect(visiblePanels[0].textContent).toContain("panel A");
    expect(visiblePanels[0].getAttribute("aria-labelledby")).toBe("demo-tab-a");
    // The inactive panel exists in the DOM but is hidden from AT.
    const inactive = document.getElementById("demo-panel-b");
    expect(inactive?.hasAttribute("hidden")).toBe(true);
  });
});

describe("SplitPane", () => {
  it("resizes by keyboard and reports aria values on the separator", () => {
    const onResize = vi.fn();
    render(
      <SplitPane
        size={300}
        min={200}
        max={400}
        onResize={onResize}
        primary={<div>viewport</div>}
        secondary={<div>inspector</div>}
        ariaLabel="调整检查器宽度"
      />
    );
    const handle = screen.getByRole("separator", { name: "调整检查器宽度" });
    expect(handle.getAttribute("aria-valuenow")).toBe("300");
    expect(handle.getAttribute("aria-valuemin")).toBe("200");
    expect(handle.getAttribute("aria-valuemax")).toBe("400");
    expect(handle.getAttribute("aria-orientation")).toBe("vertical");
    expect(handle.tabIndex).toBe(0);

    // secondary pane sits on the right: ArrowLeft widens it by 10px.
    fireEvent.keyDown(handle, { key: "ArrowLeft" });
    expect(onResize).toHaveBeenCalledWith(310);

    fireEvent.keyDown(handle, { key: "Home" });
    expect(onResize).toHaveBeenCalledWith(200);
  });
});
