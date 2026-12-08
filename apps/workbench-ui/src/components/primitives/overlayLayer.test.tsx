import React, { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Menu } from "./Menu";
import { Popover } from "./Popover";
import { OVERLAY_ROOT_ID } from "./overlayLayer";

/**
 * Regression cover for the W9 field defect: floating surfaces opened from the
 * chrome bars were `absolute` children of the bar, so `z-popover` (40) was
 * trapped inside the bar's stacking context (`z-chrome`, 10) and every later
 * sibling stacking context — the command bar, the docks — painted over them.
 * A real click on any top-bar button therefore opened an invisible,
 * unclickable surface ("顶栏按键被挡住").
 *
 * jsdom has no layout engine, so these tests pin the *structural* contract the
 * fix relies on: the panel is a child of the shared body-level overlay host
 * (never of the bar), it is `position: fixed`, and it re-enables pointer
 * events while the host itself stays click-through.
 */
function ChromeBarHarness() {
  const [popoverOpen, setPopoverOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  return (
    <div>
      <header
        data-testid="appbar"
        style={{ position: "relative", zIndex: 10, height: 26 }}
      >
        <Popover
          open={popoverOpen}
          onOpenChange={setPopoverOpen}
          ariaLabel="应用信息"
          trigger={(props) => (
            <button type="button" {...props} data-testid="appbar-info">
              信息
            </button>
          )}
        >
          <p>面板内容</p>
        </Popover>
        <Menu
          ariaLabel="更多"
          open={menuOpen}
          onOpenChange={setMenuOpen}
          items={[{ id: "about", label: "关于" }]}
          align="end"
          trigger={(props) => (
            <button type="button" {...props} data-testid="appbar-more">
              更多
            </button>
          )}
        />
      </header>
      {/* Same stacking level as the bar, but later in DOM order — this is what
          used to paint over the panel. */}
      <div
        data-testid="dock"
        style={{ position: "relative", zIndex: 10, height: 400 }}
      >
        停靠区
      </div>
    </div>
  );
}

describe("overlay layer", () => {
  it("portals a popover out of the trigger's stacking context", () => {
    render(<ChromeBarHarness />);
    fireEvent.click(screen.getByTestId("appbar-info"));

    const panel = screen.getByRole("dialog", { name: "应用信息" });
    const host = document.getElementById(OVERLAY_ROOT_ID);
    expect(host).not.toBeNull();
    expect(host?.parentElement).toBe(document.body);
    expect(host?.contains(panel)).toBe(true);
    // The defect: the panel lived inside the bar and was painted under the dock.
    expect(panel.closest('[data-testid="appbar"]')).toBeNull();
    expect(getComputedStyle(panel).position).toBe("fixed");
    expect(getComputedStyle(panel).pointerEvents).toBe("auto");
    // The host itself is click-through so it never blocks the page.
    expect(host?.style.pointerEvents).toBe("none");
  });

  it("portals a menu out of the trigger's stacking context", () => {
    render(<ChromeBarHarness />);
    fireEvent.click(screen.getByTestId("appbar-more"));

    const menu = screen.getByRole("menu", { name: "更多" });
    expect(document.getElementById(OVERLAY_ROOT_ID)?.contains(menu)).toBe(true);
    expect(menu.closest('[data-testid="appbar"]')).toBeNull();
    expect(getComputedStyle(menu).position).toBe("fixed");
  });

  it("keeps the freshly opened surface focusable (no `visibility: hidden` frame)", () => {
    // Field regression W9 A1 P2-1: the panel's first frame used to be rendered
    // with `visibility: hidden`, so the owner's auto-focus call failed silently
    // and Esc / ArrowDown did nothing in the menu that was just opened.
    render(<ChromeBarHarness />);
    fireEvent.click(screen.getByTestId("appbar-info"));
    const panel = screen.getByRole("dialog", { name: "应用信息" });
    expect(getComputedStyle(panel).visibility).not.toBe("hidden");
    expect(document.activeElement).toBe(panel);

    fireEvent.click(screen.getByTestId("appbar-more"));
    const menu = screen.getByRole("menu", { name: "更多" });
    expect(getComputedStyle(menu).visibility).not.toBe("hidden");
    expect(document.activeElement?.getAttribute("role")).toMatch(/menuitem/);
  });

  it("keeps the panel interactive: clicking an item runs it and closes the menu", () => {
    const ran: string[] = [];
    function Harness() {
      const [open, setOpen] = useState(false);
      return (
        <div style={{ position: "relative", zIndex: 10 }}>
          <Menu
            ariaLabel="视图"
            open={open}
            onOpenChange={setOpen}
            items={[{ id: "zoom", label: "缩放", onSelect: () => ran.push("zoom") }]}
            trigger={(props) => (
              <button type="button" {...props}>
                视图
              </button>
            )}
          />
        </div>
      );
    }
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: "视图" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "缩放" }));
    expect(ran).toEqual(["zoom"]);
    expect(screen.queryByRole("menu")).toBeNull();
  });
});
