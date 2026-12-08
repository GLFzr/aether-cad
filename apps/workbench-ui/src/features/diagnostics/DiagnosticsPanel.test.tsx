import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { AetherError, reportAetherError } from "../../api/errors";
import { ToastProvider } from "../../components/primitives";
import { useCadStore } from "../../store/cadStore";
import { DiagnosticsPanel } from "./DiagnosticsPanel";
import { clearDiagnostics, recordDiagnostic } from "./diagnosticsStore";

function renderPanel() {
  return render(
    <ToastProvider>
      <DiagnosticsPanel />
    </ToastProvider>
  );
}

beforeEach(() => {
  clearDiagnostics();
  useCadStore.setState({ lastError: null, backendUrl: "http://kernel.test", mockMode: false });
});

describe("DiagnosticsPanel", () => {
  it("aggregates cadStore.lastError, API/MCP errors and delivery receipts", async () => {
    useCadStore.setState({ lastError: "Kernel reported status 'maintenance'." });
    recordDiagnostic({
      source: "export",
      status: "refused",
      severity: "warning",
      kind: "refused",
      summary: "STEP: IGES export requires the analytic B-Rep",
      detail: "kernel reason: requires analytic B-Rep",
    });
    recordDiagnostic({
      source: "import",
      status: "live",
      severity: "info",
      kind: "receipt",
      summary: "STEP · bracket.stp",
    });

    renderPanel();

    const entries = await screen.findAllByTestId("diagnostic-entry");
    expect(entries).toHaveLength(3);
    const text = entries.map((entry) => entry.textContent ?? "").join("\n");
    expect(text).toContain("IGES export requires the analytic B-Rep");
    expect(text).toContain("bracket.stp");
    expect(text).toContain("maintenance");
    // Four-state badge: the receipt is live, the refusal is refused, and the
    // workspace error is unknown (never green).
    const statuses = new Set(entries.map((entry) => entry.getAttribute("data-status")));
    expect(statuses.has("live")).toBe(true);
    expect(statuses.has("refused")).toBe(true);
    expect(statuses.has("unknown")).toBe(true);
  });

  it("renders the four-state honesty legend with the frozen i18n labels", async () => {
    renderPanel();
    const legend = await screen.findByTestId("diagnostics-legend");
    expect(legend.textContent).toContain("正常");
    expect(legend.textContent).toContain("已降级");
    expect(legend.textContent).toContain("已拒绝");
    expect(legend.textContent).toContain("未结算");
    // Six-state contract (plan C12): library-only / absent are honest states too.
    expect(legend.textContent).toContain("仅库级");
    expect(legend.textContent).toContain("未实现");
    expect(legend.querySelectorAll('[data-testid="status-pill"]')).toHaveLength(6);
  });

  it("toasts a new API error loudly but a refusal only as a warning", async () => {
    renderPanel();
    await screen.findByTestId("diagnostics-panel");

    act(() => {
      reportAetherError(
        new AetherError({
          kind: "transport",
          message: "Cannot reach the AETHER kernel",
          source: "api",
          retryable: true,
        })
      );
    });

    const errorToast = await screen.findByTestId("toast");
    expect(errorToast.getAttribute("data-kind")).toBe("error");
    expect(errorToast.getAttribute("role")).toBe("alert");
    expect(errorToast.textContent).toContain("新的错误记录");
    expect(errorToast.textContent).toContain("Cannot reach the AETHER kernel");

    act(() => {
      reportAetherError(
        new AetherError({
          kind: "refused",
          message: "drawing needs the analytic B-Rep",
          reason: "drawing needs the analytic B-Rep",
          source: "mcp",
        })
      );
    });

    await waitFor(() => {
      const toasts = screen.getAllByTestId("toast");
      expect(toasts.some((toast) => toast.getAttribute("data-kind") === "warning")).toBe(true);
      const refused = toasts.find((toast) => toast.textContent?.includes("新的「不支持」记录"));
      expect(refused).toBeTruthy();
      expect(refused?.getAttribute("data-kind")).toBe("warning");
    });
  });

  it("expands an entry, copies the raw payload and runs the retry action", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    const retry = vi.fn();
    recordDiagnostic({
      source: "export",
      status: "refused",
      severity: "warning",
      kind: "refused",
      summary: "HLR SVG unsupported",
      detail: "reason: requires analytic B-Rep",
      payload: { channel: "hlr_svg", unavailable: "requires analytic B-Rep" },
      retry,
      retryLabel: "重试",
    });

    renderPanel();
    const row = (await screen.findAllByTestId("diagnostic-entry"))[0];
    const expander = row.querySelector("button[aria-expanded]");
    expect(expander).toBeTruthy();
    fireEvent.click(expander as HTMLButtonElement);

    const detail = await screen.findByTestId("diagnostic-detail");
    expect(detail.textContent).toContain("requires analytic B-Rep");
    const payload = screen.getByTestId("diagnostic-payload");
    expect(payload.textContent).toContain("hlr_svg");

    fireEvent.click(screen.getByTestId("diagnostic-copy"));
    await waitFor(() => expect(writeText).toHaveBeenCalledTimes(1));
    const copiedText = String(writeText.mock.calls[0][0]);
    expect(copiedText).toContain("HLR SVG unsupported");
    expect(copiedText).toContain("requires analytic B-Rep");

    fireEvent.click(screen.getByTestId("diagnostic-retry"));
    expect(retry).toHaveBeenCalledTimes(1);
    await waitFor(() =>
      expect(screen.getAllByTestId("toast").some((toast) => toast.textContent?.includes("已触发重试"))).toBe(true)
    );
  });
});
