import React, { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { Menu } from "./Menu";
import type { MenuItemDescriptor } from "./Menu";

function Harness({ items, onOpenChange }: { items: MenuItemDescriptor[]; onOpenChange?: (open: boolean) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <Menu
      ariaLabel="文件菜单"
      items={items}
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        onOpenChange?.(next);
      }}
      trigger={(props) => (
        <button {...props} type="button">
          文件
        </button>
      )}
    />
  );
}

describe("Menu", () => {
  it("opens from the trigger, exposes menu semantics and runs the selected item", () => {
    const onNew = vi.fn();
    const onOpenChange = vi.fn();
    render(
      <Harness
        onOpenChange={onOpenChange}
        items={[
          { id: "new", label: "新建", shortcut: "⌘N", onSelect: onNew },
          { id: "open", label: "打开…" },
        ]}
      />
    );

    const trigger = screen.getByRole("button", { name: "文件" });
    expect(trigger.getAttribute("aria-haspopup")).toBe("menu");
    expect(trigger.getAttribute("aria-expanded")).toBe("false");

    fireEvent.click(trigger);
    expect(onOpenChange).toHaveBeenCalledWith(true);
    const menu = screen.getByRole("menu", { name: "文件菜单" });
    expect(menu).toBeTruthy();

    const newItem = screen.getByRole("menuitem", { name: /新建/ });
    expect(newItem.textContent).toContain("⌘N");
    // first enabled item receives focus when the menu opens
    expect(document.activeElement).toBe(newItem);

    fireEvent.click(newItem);
    expect(onNew).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("marks disabled items with a reason and skips them with the arrow keys", () => {
    render(
      <Harness
        items={[
          { id: "a", label: "第一个" },
          { id: "b", label: "撤销", disabled: true, disabledReason: "没有可撤销的操作" },
          { id: "c", label: "重做" },
        ]}
      />
    );
    fireEvent.click(screen.getByRole("button", { name: "文件" }));
    const disabled = screen.getByRole("menuitem", { name: /撤销/ });
    expect(disabled.getAttribute("aria-disabled")).toBe("true");
    expect(disabled.getAttribute("title")).toBe("没有可撤销的操作");
    expect(disabled).toHaveProperty("disabled", true);

    const first = screen.getByRole("menuitem", { name: /第一个/ });
    const third = screen.getByRole("menuitem", { name: /重做/ });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(screen.getByRole("menu"), { key: "ArrowDown" });
    expect(document.activeElement).toBe(third);
  });

  it("closes on Escape and returns focus to the trigger", () => {
    render(<Harness items={[{ id: "a", label: "关闭" }]} />);
    const trigger = screen.getByRole("button", { name: "文件" });
    fireEvent.click(trigger);
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });
});
