import React, { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { Checkbox } from "./Checkbox";
import { SliderField } from "./SliderField";
import { Field } from "./Field";
import { Badge } from "./Badge";
import { EmptyState } from "./EmptyState";
import { ErrorState } from "./ErrorState";
import { Skeleton, SkeletonText } from "./Skeleton";
import { Spinner } from "./Spinner";
import { ConfirmDialog } from "./ConfirmDialog";

describe("Checkbox", () => {
  it("is a labelled native checkbox that reports its changes", () => {
    function Harness() {
      const [checked, setChecked] = useState(false);
      return (
        <Checkbox
          checked={checked}
          onCheckedChange={setChecked}
          label="显示参考几何"
          description="辅助线不受影响"
        />
      );
    }
    render(<Harness />);
    const checkbox = screen.getByRole("checkbox", { name: /显示参考几何/ });
    expect((checkbox as HTMLInputElement).checked).toBe(false);
    fireEvent.click(checkbox);
    expect((checkbox as HTMLInputElement).checked).toBe(true);
  });

  it("supports the indeterminate third state", () => {
    render(
      <Checkbox checked={false} indeterminate onCheckedChange={() => undefined} label="部分选中" />
    );
    const checkbox = screen.getByRole("checkbox", { name: "部分选中" }) as HTMLInputElement;
    expect(checkbox.indeterminate).toBe(true);
  });
});

describe("SliderField", () => {
  it("reports a formatted aria-valuetext and updates through the native range", () => {
    function Harness() {
      const [value, setValue] = useState(12.5);
      return (
        <SliderField
          label="半径"
          value={value}
          onChange={setValue}
          min={0}
          max={20}
          step={0.5}
          unit="mm"
        />
      );
    }
    render(<Harness />);
    const slider = screen.getByRole("slider");
    expect(slider.getAttribute("aria-valuetext")).toBe("12.50 mm");
    expect(slider.getAttribute("aria-valuemin")).toBe("0");
    expect(slider.getAttribute("aria-valuemax")).toBe("20");

    fireEvent.change(slider, { target: { value: "15" } });
    expect(document.querySelector("output")?.textContent).toBe("15.00 mm");
  });
});

describe("Field", () => {
  it("wires label and hint ids for assistive tech", () => {
    render(
      <Field label="壁厚" htmlFor="thickness" hint="范围 1–10 mm">
        <input id="thickness" aria-describedby="thickness-hint" />
      </Field>
    );
    expect(screen.getByText("壁厚")).toBeTruthy();
    expect(document.getElementById("thickness-hint")?.textContent).toBe("范围 1–10 mm");
  });

  it("replaces the hint with an alert-styled error when invalid", () => {
    render(
      <Field label="半径" htmlFor="radius" hint="范围 1–10 mm" error="必须大于 0">
        <input id="radius" aria-invalid="true" aria-describedby="radius-error" />
      </Field>
    );
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toBe("必须大于 0");
    expect(alert.id).toBe("radius-error");
    expect(document.getElementById("radius-hint")).toBeNull();
  });
});

describe("feedback surfaces", () => {
  it("Badge exposes its variant", () => {
    const { container } = render(<Badge variant="success">已建成</Badge>);
    const badge = container.querySelector("[data-variant]");
    expect(badge?.getAttribute("data-variant")).toBe("success");
    expect(badge?.textContent).toBe("已建成");
  });

  it("EmptyState explains what is empty", () => {
    render(<EmptyState title="没有选中对象" description="在视口中点击一个面或边" />);
    expect(screen.getByTestId("empty-state").textContent).toContain("没有选中对象");
    expect(screen.getByTestId("empty-state").textContent).toContain("在视口中点击");
  });

  it("ErrorState is an alert with retry", () => {
    const onRetry = vi.fn();
    render(<ErrorState title="求值失败" details="kernel: R > max" onRetry={onRetry} />);
    expect(screen.getByRole("alert").textContent).toContain("kernel: R > max");
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it("Skeleton and Spinner are decorative / announced respectively", () => {
    render(
      <>
        <Skeleton width={80} height={12} />
        <SkeletonText lines={2} />
        <Spinner />
      </>
    );
    const skeletons = screen.getAllByTestId("skeleton");
    expect(skeletons.length).toBeGreaterThan(0);
    expect(skeletons[0].getAttribute("aria-hidden")).toBe("true");
    expect(screen.getByTestId("skeleton-text").getAttribute("aria-hidden")).toBe("true");
    expect(screen.getByRole("status").getAttribute("aria-label")).toBe("正在加载");
  });
});

describe("ConfirmDialog", () => {
  it("renders both actions and reports confirm/cancel", () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    render(
      <ConfirmDialog
        open
        title="删除特征"
        description="该操作不可撤销"
        tone="destructive"
        onConfirm={onConfirm}
        onCancel={onCancel}
      />
    );
    const dialog = screen.getByRole("dialog");
    expect(dialog.textContent).toContain("该操作不可撤销");
    fireEvent.click(screen.getByRole("button", { name: "确认" }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });
});
