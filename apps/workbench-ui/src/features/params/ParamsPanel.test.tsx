/**
 * WP-G5 · ParamsPanel tests (jsdom)
 * ============================================================================
 * Covers: grouping, collapsing, search/empty state, value formatting, tolerance
 * formatting (symmetric / asymmetric / absent), the three mutability states,
 * store edit transaction, inline out-of-range rejection, slider debounce,
 * rebuild-pending + failure states, keyboard stepping and the frozen
 * `param-control-<name>` test id contract.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useCadStore } from "../../store/cadStore";
import { seedMockWorkbenchStore } from "../../test/fixtures";
import {
  PARAM_SLIDER_DEBOUNCE_MS,
  ParamsPanel,
  paramControlTestId,
  paramPendingTestId,
} from "./index";
import { makeMutabilityParameters } from "./fixtures";

function row(name: string): HTMLElement {
  return screen.getByTestId(paramControlTestId(name));
}

function spinbutton(name: string): HTMLInputElement {
  return within(row(name)).getByRole("spinbutton") as HTMLInputElement;
}

function slider(name: string): HTMLInputElement {
  return within(row(name)).getByRole("slider") as HTMLInputElement;
}

describe("ParamsPanel", () => {
  beforeEach(() => {
    seedMockWorkbenchStore();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("renders contract groups with formatted values, slider ranges and PMI tolerances", () => {
    render(<ParamsPanel />);

    expect(screen.getByTestId("params-summary").textContent).toContain("5 项");
    expect(within(row("body_length")).getByText("Valve Body", { exact: false })).toBeTruthy();
    expect(spinbutton("body_length").value).toBe("120.00");
    expect(row("body_length").textContent).toContain("滑杆范围");
    expect(row("body_length").textContent).toContain("60.00 mm – 250.00 mm");
    expect(within(row("bore_diam")).getByText("±0.021")).toBeTruthy();
  });

  it("collapses and expands a contract group", () => {
    render(<ParamsPanel />);
    const groupButton = screen.getByRole("button", { name: /Valve Body/ });
    expect(groupButton.getAttribute("aria-expanded")).toBe("true");

    fireEvent.click(groupButton);
    expect(groupButton.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByTestId(paramControlTestId("body_length"))).toBeNull();

    fireEvent.click(groupButton);
    expect(screen.getByTestId(paramControlTestId("body_length"))).toBeTruthy();
  });

  it("filters by label / name / group and shows an empty state for no matches", () => {
    render(<ParamsPanel />);
    const search = screen.getByTestId("params-search");

    fireEvent.change(search, { target: { value: "bore" } });
    expect(screen.getByTestId(paramControlTestId("bore_diam"))).toBeTruthy();
    expect(screen.queryByTestId(paramControlTestId("body_length"))).toBeNull();

    fireEvent.change(search, { target: { value: "zzz" } });
    expect(screen.getByText("无匹配参数")).toBeTruthy();

    fireEvent.change(search, { target: { value: "" } });
    expect(screen.getByTestId(paramControlTestId("body_length"))).toBeTruthy();
  });

  it("formats asymmetric tolerances from the contract and omits absent ones", () => {
    useCadStore.setState({ parameters: makeMutabilityParameters() });
    render(<ParamsPanel />);

    expect(within(row("width")).getByText("±0.02")).toBeTruthy();
    expect(within(row("height")).getByText("+0.02 / −0.01")).toBeTruthy();
    expect(row("thickness").textContent).not.toContain("±0");
  });

  it("renders the three mutability states and explains them on click", () => {
    useCadStore.setState({ parameters: makeMutabilityParameters() });
    render(<ParamsPanel />);

    expect(within(row("width")).getByText("可编辑")).toBeTruthy();
    expect(within(row("height")).getByText("引用（谨慎）")).toBeTruthy();
    expect(within(row("thickness")).getByText("表达式（只读）")).toBeTruthy();

    expect(spinbutton("width").readOnly).toBe(false);
    expect(spinbutton("height").readOnly).toBe(false);
    expect(spinbutton("thickness").readOnly).toBe(true);
    expect(within(row("thickness")).queryByRole("slider")).toBeNull();

    fireEvent.click(within(row("thickness")).getByRole("button", { name: /可变性/ }));
    const note = within(row("thickness")).getByRole("note");
    expect(note.textContent).toContain("表达式");
  });

  it("commits numeric edits through the injected store seam", () => {
    const onCommitParameter = vi.fn();
    render(<ParamsPanel onCommitParameter={onCommitParameter} />);

    const input = spinbutton("body_length");
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "150" } });
    fireEvent.blur(input);

    expect(onCommitParameter).toHaveBeenCalledTimes(1);
    expect(onCommitParameter).toHaveBeenCalledWith("body_length", 150);
  });

  it("writes the edited literal back into the source through the real store", () => {
    render(<ParamsPanel />);

    const input = spinbutton("body_length");
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "150" } });
    fireEvent.blur(input);

    const state = useCadStore.getState();
    expect(state.parameters.find((param) => param.name === "body_length")?.value).toBe(150);
    expect(state.sourceCode).toContain("param body_length = 150.000mm");
  });

  it("rejects an out-of-range typed value inline instead of committing a clamped one", () => {
    const onCommitParameter = vi.fn();
    render(<ParamsPanel onCommitParameter={onCommitParameter} />);

    const input = spinbutton("body_length");
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "999" } });
    fireEvent.blur(input);

    expect(within(row("body_length")).getByText(/超出参数契约范围/)).toBeTruthy();
    expect(onCommitParameter).not.toHaveBeenCalled();
    expect(input.getAttribute("aria-invalid")).toBe("true");
  });

  it("debounces slider drags and commits one transaction", () => {
    vi.useFakeTimers();
    const onCommitParameter = vi.fn();
    render(<ParamsPanel onCommitParameter={onCommitParameter} />);

    const range = slider("body_length");
    fireEvent.change(range, { target: { value: "130" } });
    fireEvent.change(range, { target: { value: "140" } });
    fireEvent.change(range, { target: { value: "150" } });
    expect(onCommitParameter).not.toHaveBeenCalled();

    act(() => {
      vi.advanceTimersByTime(PARAM_SLIDER_DEBOUNCE_MS - 1);
    });
    expect(onCommitParameter).not.toHaveBeenCalled();

    act(() => {
      vi.advanceTimersByTime(2);
    });
    expect(onCommitParameter).toHaveBeenCalledTimes(1);
    expect(onCommitParameter).toHaveBeenCalledWith("body_length", 150);
  });

  it("shows the inline rebuilding state while pendingBackendSync is true", () => {
    useCadStore.setState({ pendingBackendSync: true });
    render(<ParamsPanel />);

    expect(screen.getByTestId("params-pending")).toBeTruthy();
    expect(screen.getByTestId(paramPendingTestId("body_length"))).toBeTruthy();
    expect(screen.getByTestId(paramPendingTestId("body_length")).textContent).toContain("重建中");
  });

  it("surfaces lastError with the raw reason and a retry action", () => {
    const onRetrySync = vi.fn();
    useCadStore.setState({ lastError: "kernel exploded: FIL_L24", pendingBackendSync: false });
    render(<ParamsPanel onRetrySync={onRetrySync} />);

    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain("参数重建失败");
    expect(alert.textContent).toContain("kernel exploded: FIL_L24");

    fireEvent.click(within(alert).getByRole("button", { name: /重试/ }));
    expect(onRetrySync).toHaveBeenCalledTimes(1);
  });

  it("steps the value with the keyboard and commits once", () => {
    const onCommitParameter = vi.fn();
    render(<ParamsPanel onCommitParameter={onCommitParameter} />);

    const input = spinbutton("body_length");
    fireEvent.focus(input);
    fireEvent.keyDown(input, { key: "ArrowUp" });

    expect(onCommitParameter).toHaveBeenCalledTimes(1);
    expect(onCommitParameter).toHaveBeenCalledWith("body_length", 120.5);
  });

  it("exposes spinbutton/slider a11y bounds and keeps the design-table action pending", () => {
    render(<ParamsPanel />);

    const input = spinbutton("body_length");
    expect(input.getAttribute("role")).toBe("spinbutton");
    expect(input.getAttribute("aria-valuemin")).toBe("60");
    expect(input.getAttribute("aria-valuemax")).toBe("250");
    expect(input.getAttribute("aria-valuenow")).toBe("120");

    const range = slider("body_length");
    expect(range.getAttribute("aria-valuemin")).toBe("60");
    expect(range.getAttribute("aria-valuemax")).toBe("250");
    expect(range.getAttribute("aria-valuetext")).toContain("mm");

    expect(screen.getAllByText(/非规格边界/).length).toBeGreaterThan(0);

    const designTable = screen.getByTestId("params-design-table") as HTMLButtonElement;
    expect(designTable.disabled).toBe(true);
    expect(designTable.title).toContain("G6");
    expect((screen.getByTestId("params-reset") as HTMLButtonElement).disabled).toBe(true);
  });
});
