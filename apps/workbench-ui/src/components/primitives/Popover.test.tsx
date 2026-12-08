import React, { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Popover } from "./Popover";

/**
 * The part of the trigger contract that must be spread by the caller.
 * `Popover` owns the button element (ref / aria / click / keydown).
 */
function Harness() {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState("");
  return (
    <Popover
      open={open}
      // Inline callback on purpose: this is the shape that used to re-run the
      // open effect on every parent render (review P1-3).
      onOpenChange={(next) => setOpen(next)}
      ariaLabel="布局面板"
      trigger={(props) => (
        <button type="button" {...props}>
          打开
        </button>
      )}
    >
      <input
        aria-label="草稿"
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
      />
    </Popover>
  );
}

describe("Popover", () => {
  it("focuses the panel on open and keeps focus in a field across parent re-renders", () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: "打开" }));

    const panel = screen.getByRole("dialog", { name: "布局面板" });
    expect(document.activeElement).toBe(panel);

    const input = screen.getByRole("textbox", { name: "草稿" }) as HTMLInputElement;
    input.focus();
    expect(document.activeElement).toBe(input);

    // Each keystroke updates parent state → the parent re-renders.
    fireEvent.change(input, { target: { value: "a" } });
    expect(document.activeElement).toBe(input);
    fireEvent.change(input, { target: { value: "ab" } });
    expect(document.activeElement).toBe(input);
    expect(input.value).toBe("ab");
  });

  it("closes on Escape and returns focus to the trigger", () => {
    render(<Harness />);
    const trigger = screen.getByRole("button", { name: "打开" });
    fireEvent.click(trigger);

    const panel = screen.getByRole("dialog", { name: "布局面板" });
    fireEvent.keyDown(panel, { key: "Escape" });

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });
});
