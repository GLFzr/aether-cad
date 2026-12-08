import React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { ToastProvider, useToast } from "./Toast";
import type { ToastOptions } from "./Toast";

function Trigger({ build }: { build: ToastOptions }) {
  const { toast } = useToast();
  return (
    <button type="button" onClick={() => toast(build)}>
      fire
    </button>
  );
}

describe("Toast", () => {
  it("shows a toast and auto-dismisses it after the timeout", async () => {
    render(
      <ToastProvider defaultDurationMs={30}>
        <Trigger build={{ title: "已导出 Part_stp.stp", kind: "success" }} />
      </ToastProvider>
    );

    expect(screen.queryByTestId("toast")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "fire" }));

    const toast = screen.getByTestId("toast");
    expect(toast.getAttribute("role")).toBe("status");
    expect(toast.textContent).toContain("已导出");

    await waitFor(() => expect(screen.queryByTestId("toast")).toBeNull(), { timeout: 2000 });
  });

  it("announces errors assertively and exposes an action button", () => {
    const onAction = vi.fn();
    render(
      <ToastProvider>
        <Trigger
          build={{
            title: "导出失败",
            kind: "error",
            durationMs: 0,
            action: { label: "查看日志", onClick: onAction },
          }}
        />
      </ToastProvider>
    );

    fireEvent.click(screen.getByRole("button", { name: "fire" }));
    const toast = screen.getByTestId("toast");
    expect(toast.getAttribute("role")).toBe("alert");
    expect(screen.getByRole("region", { name: "通知" })).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "查看日志" }));
    expect(onAction).toHaveBeenCalledTimes(1);
  });

  it("can be dismissed by the user", () => {
    render(
      <ToastProvider>
        <Trigger build={{ title: "提示", kind: "info", durationMs: 0 }} />
      </ToastProvider>
    );
    fireEvent.click(screen.getByRole("button", { name: "fire" }));
    fireEvent.click(screen.getByRole("button", { name: "关闭通知" }));
    expect(screen.queryByTestId("toast")).toBeNull();
  });
});
