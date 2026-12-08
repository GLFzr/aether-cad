/**
 * WP-G2 · Shortcut engine tests
 * ---------------------------------------------------------------------------
 * Covers the typing guard (with the ⌘K exception), platform modifier mapping,
 * scope suppression priority, reserved keys, IME composition and the hook.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render } from "@testing-library/react";

import { commandRegistry } from "../commands/registry";
import {
  handleShortcutEvent,
  isTextEntryTarget,
  pushShortcutScope,
  resetShortcutScopes,
  useShortcuts,
  type ShortcutKeyEvent,
} from "./useShortcuts";

function keyEvent(overrides: Partial<ShortcutKeyEvent> & Pick<ShortcutKeyEvent, "key">): ShortcutKeyEvent {
  return {
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    target: document.body,
    preventDefault: vi.fn(),
    ...overrides,
  };
}

beforeEach(() => {
  resetShortcutScopes();
});

describe("handleShortcutEvent", () => {
  it("dispatches the bound command for an unmodified viewport key", () => {
    const dispatch = vi.fn();
    const event = keyEvent({ key: "f" });
    expect(handleShortcutEvent(event, { platform: "other", dispatch })).toBe(true);
    expect(event.preventDefault).toHaveBeenCalled();
    expect(dispatch).toHaveBeenCalledWith("view.fit");
  });

  it("never hijacks typing inside a text field, except ⌘K", () => {
    const input = document.createElement("input");
    document.body.appendChild(input);
    const typingDispatch = vi.fn();

    const typing = keyEvent({ key: "f", target: input });
    expect(handleShortcutEvent(typing, { platform: "other", dispatch: typingDispatch })).toBe(false);
    expect(typingDispatch).not.toHaveBeenCalled();

    const palette = keyEvent({ key: "k", ctrlKey: true, target: input });
    expect(handleShortcutEvent(palette, { platform: "other", dispatch: typingDispatch })).toBe(true);
    expect(typingDispatch).toHaveBeenCalledWith("help.palette");
    input.remove();
  });

  it("ignores IME composition and events already handled by a child", () => {
    const dispatch = vi.fn();
    expect(handleShortcutEvent(keyEvent({ key: "f", isComposing: true }), { dispatch })).toBe(false);
    expect(handleShortcutEvent(keyEvent({ key: "f", defaultPrevented: true }), { dispatch })).toBe(false);
    expect(dispatch).not.toHaveBeenCalled();
  });

  it("suppresses viewport keys while the line editor or a modal owns the keyboard", () => {
    const dispatch = vi.fn();
    const releaseLineEditor = pushShortcutScope("line-editor");
    expect(handleShortcutEvent(keyEvent({ key: "f" }), { dispatch })).toBe(false);
    releaseLineEditor();
    expect(handleShortcutEvent(keyEvent({ key: "f" }), { dispatch })).toBe(true);

    const releaseModal = pushShortcutScope("modal");
    const modalDispatch = vi.fn();
    expect(handleShortcutEvent(keyEvent({ key: "f" }), { dispatch: modalDispatch })).toBe(false);
    // ⌘K is allowed inside a modal (macOS-like palette toggle).
    expect(
      handleShortcutEvent(keyEvent({ key: "k", ctrlKey: true }), { platform: "other", dispatch: modalDispatch })
    ).toBe(true);
    expect(modalDispatch).toHaveBeenCalledTimes(1);
    releaseModal();
  });

  it("does not fire reserved chords and opens help with F1", () => {
    const dispatch = vi.fn();
    expect(
      handleShortcutEvent(keyEvent({ key: "w", ctrlKey: true }), { platform: "other", dispatch })
    ).toBe(false);
    expect(handleShortcutEvent(keyEvent({ key: "F1" }), { dispatch })).toBe(true);
    expect(dispatch).toHaveBeenCalledWith("help.shortcuts");
  });

  it("detects text-entry targets", () => {
    const input = document.createElement("input");
    const checkbox = document.createElement("input");
    checkbox.type = "checkbox";
    const div = document.createElement("div");
    const editable = document.createElement("div");
    editable.setAttribute("contenteditable", "true");
    const editableChild = document.createElement("span");
    editable.appendChild(editableChild);
    expect(isTextEntryTarget(input)).toBe(true);
    expect(isTextEntryTarget(checkbox)).toBe(false);
    expect(isTextEntryTarget(div)).toBe(false);
    expect(isTextEntryTarget(editable)).toBe(true);
    expect(isTextEntryTarget(editableChild)).toBe(true);
  });
});

describe("useShortcuts hook", () => {
  function Harness() {
    useShortcuts();
    return null;
  }

  it("installs a window listener while mounted", () => {
    const dispatchSpy = vi
      .spyOn(commandRegistry, "dispatch")
      .mockResolvedValue({ id: "help.shortcuts", outcome: "executed" });
    const { unmount } = render(<Harness />);
    fireEvent.keyDown(window, { key: "F1" });
    expect(dispatchSpy).toHaveBeenCalledTimes(1);
    expect(dispatchSpy.mock.calls[0][0]).toBe("help.shortcuts");

    unmount();
    dispatchSpy.mockClear();
    fireEvent.keyDown(window, { key: "F1" });
    expect(dispatchSpy).not.toHaveBeenCalled();
    dispatchSpy.mockRestore();
  });
});
