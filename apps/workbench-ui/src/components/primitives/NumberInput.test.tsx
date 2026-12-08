import React, { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { NumberInput } from "./NumberInput";
import { formatNumber, parseNumericInput, stepNumber } from "./format";

type HarnessProps = Omit<React.ComponentProps<typeof NumberInput>, "value" | "onChange"> & {
  readonly value: number;
};

function Harness({ value: initialValue, ...rest }: HarnessProps) {
  const [value, setValue] = useState(initialValue);
  return <NumberInput {...rest} value={value} onChange={setValue} />;
}

describe("NumberInput", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("exposes spinbutton semantics and the unit suffix", () => {
    render(<Harness value={12.5} min={0} max={100} step={0.1} unit="mm" label="壁厚" />);
    const input = screen.getByRole("spinbutton");
    expect(input.getAttribute("aria-valuenow")).toBe("12.5");
    expect(input.getAttribute("aria-valuemin")).toBe("0");
    expect(input.getAttribute("aria-valuemax")).toBe("100");
    expect(input.getAttribute("aria-valuetext")).toBe("12.5 mm");
    expect(input.getAttribute("inputmode")).toBe("decimal");
    expect(screen.getByText("mm")).toBeTruthy();
  });

  it("clamps out-of-range commits instead of mutating with a bad value", () => {
    render(<Harness value={5} min={0} max={10} step={1} />);
    const input = screen.getByRole("spinbutton") as HTMLInputElement;

    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "99" } });
    fireEvent.blur(input);
    expect(input.value).toBe("10");

    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "-4" } });
    fireEvent.blur(input);
    expect(input.value).toBe("0");
  });

  it("steps with the ± buttons and with ↑/↓ (Shift accelerates)", () => {
    render(<Harness value={5} min={0} max={100} step={1} />);
    const input = screen.getByRole("spinbutton") as HTMLInputElement;

    fireEvent.click(screen.getByRole("button", { name: "增加" }));
    expect(input.value).toBe("6");

    fireEvent.click(screen.getByRole("button", { name: "减少" }));
    expect(input.value).toBe("5");

    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(input.value).toBe("6");

    fireEvent.keyDown(input, { key: "ArrowUp", shiftKey: true });
    expect(input.value).toBe("16");
  });

  it("supports Alt fine-stepping in a fine-grained field", () => {
    render(<Harness value={5} min={0} max={100} step={0.1} />);
    const input = screen.getByRole("spinbutton") as HTMLInputElement;

    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(input.value).toBe("4.9");

    // Fine step is 1/10 of the step, rounded to the field precision (1 decimal).
    fireEvent.keyDown(input, { key: "ArrowDown", altKey: true });
    expect(input.value).toBe("4.9");

    fireEvent.keyDown(input, { key: "ArrowUp", shiftKey: true });
    expect(input.value).toBe("5.9");
  });

  it("rejects unparsable text with an aria-invalid message and keeps the value", () => {
    render(<Harness value={3} step={1} />);
    const input = screen.getByRole("spinbutton") as HTMLInputElement;

    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "abc" } });
    fireEvent.blur(input);

    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(screen.getByRole("alert").textContent).toBe("请输入有效数字");
    expect(input.value).toBe("3");
  });

  it("reverts the draft on Escape", () => {
    render(<Harness value={7} step={1} />);
    const input = screen.getByRole("spinbutton") as HTMLInputElement;

    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "42" } });
    fireEvent.keyDown(input, { key: "Escape" });
    fireEvent.blur(input);
    expect(input.value).toBe("7");
  });

  // ── P1-4: `onCommit` is one transaction per user action ────────────────────
  describe("commit is emitted once and only for real changes", () => {
    it("commits exactly once when Enter is followed by blur", () => {
      const onCommit = vi.fn();
      const onChange = vi.fn();
      function CountedHarness() {
        const [value, setValue] = useState(5);
        return (
          <NumberInput
            value={value}
            min={0}
            max={10}
            step={1}
            onChange={(next) => {
              onChange(next);
              setValue(next);
            }}
            onCommit={onCommit}
          />
        );
      }
      render(<CountedHarness />);
      const input = screen.getByRole("spinbutton") as HTMLInputElement;

      fireEvent.focus(input);
      fireEvent.change(input, { target: { value: "8" } });
      fireEvent.keyDown(input, { key: "Enter" });
      fireEvent.blur(input);

      expect(onCommit).toHaveBeenCalledTimes(1);
      expect(onCommit).toHaveBeenLastCalledWith(8);
      // Enter already committed; blur must not emit a second transaction.
      expect(onChange).toHaveBeenCalledTimes(1);
      expect(input.value).toBe("8");
    });

    it("does not commit after Escape restored the draft (then blur)", () => {
      const onCommit = vi.fn();
      const onChange = vi.fn();
      render(
        <NumberInput value={7} min={0} max={100} step={1} onChange={onChange} onCommit={onCommit} />
      );
      const input = screen.getByRole("spinbutton") as HTMLInputElement;

      fireEvent.focus(input);
      fireEvent.change(input, { target: { value: "42" } });
      fireEvent.keyDown(input, { key: "Escape" });
      fireEvent.blur(input);

      expect(onCommit).not.toHaveBeenCalled();
      expect(onChange).not.toHaveBeenCalled();
      expect(input.value).toBe("7");
    });

    it("does not commit a step that a clamp leaves unchanged", () => {
      const atMax = vi.fn();
      const { unmount } = render(
        <NumberInput value={10} min={0} max={10} step={1} onChange={vi.fn()} onCommit={atMax} />
      );
      const maxInput = screen.getByRole("spinbutton") as HTMLInputElement;
      fireEvent.keyDown(maxInput, { key: "ArrowUp" });
      fireEvent.click(screen.getByRole("button", { name: "增加" }));
      expect(atMax).not.toHaveBeenCalled();
      unmount();

      const atMin = vi.fn();
      render(
        <NumberInput value={0} min={0} max={10} step={1} onChange={vi.fn()} onCommit={atMin} />
      );
      const minInput = screen.getByRole("spinbutton") as HTMLInputElement;
      fireEvent.keyDown(minInput, { key: "ArrowDown" });
      fireEvent.click(screen.getByRole("button", { name: "减少" }));
      expect(atMin).not.toHaveBeenCalled();
    });

    it("commits once for a normal edit", () => {
      const onCommit = vi.fn();
      render(<Harness value={5} min={0} max={10} step={1} onCommit={onCommit} />);
      const input = screen.getByRole("spinbutton") as HTMLInputElement;

      fireEvent.focus(input);
      fireEvent.change(input, { target: { value: "6" } });
      fireEvent.blur(input);

      expect(onCommit).toHaveBeenCalledTimes(1);
      expect(onCommit).toHaveBeenLastCalledWith(6);
    });
  });
});

describe("format helpers (frozen NumberFormatSpec entry point)", () => {
  it("formats precision, unit spacing and sign", () => {
    expect(formatNumber(12.345, { precision: 2, unit: "mm" })).toBe("12.35 mm");
    expect(formatNumber(12.345, { precision: 2, unit: "mm", spaceBeforeUnit: false })).toBe(
      "12.35mm"
    );
    expect(formatNumber(2, { precision: 0, unit: "%", showSign: true })).toBe("+2 %");
    expect(formatNumber(Number.NaN, {})).toBe("—");
  });

  it("parses unit-suffixed input, clamps and steps", () => {
    expect(parseNumericInput("12.5 mm", { unit: "mm" })).toBe(12.5);
    expect(parseNumericInput("", {})).toBeNull();
    expect(parseNumericInput("abc", {})).toBeNull();
    expect(parseNumericInput("99", { max: 10 })).toBe(10);
    expect(stepNumber(5, 1, { step: 1 })).toBe(6);
    expect(stepNumber(5, 1, { step: 1 }, { shift: true })).toBe(15);
  });
});
