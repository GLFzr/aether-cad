/**
 * WP-G2 · Keymap tests
 * ---------------------------------------------------------------------------
 * Covers platform modifier semantics, chord formatting, the reserved-key
 * blacklist, conflict-free declarative bindings and the conflict-resolution
 * decisions documented in `keys.ts`.
 */
import { describe, expect, it } from "vitest";

import {
  KEYMAP,
  KEY_BINDINGS,
  RESERVED_CHORDS,
  assertKeymapValid,
  canonicalizeChord,
  findKeyBinding,
  findKeymapConflicts,
  formatChord,
  formatChordCaps,
  getBindingForChord,
  isReservedChord,
  normalizeKeyboardEvent,
  parseChord,
} from "./keys";

describe("keys · platform modifiers", () => {
  it("prints ⌘ on macOS and Ctrl elsewhere", () => {
    expect(formatChord("mod+k", "mac")).toBe("⌘K");
    expect(formatChord("mod+k", "other")).toBe("Ctrl+K");
    expect(formatChord("shift+mod+z", "mac")).toBe("⇧⌘Z");
    expect(formatChord("shift+mod+z", "other")).toBe("Ctrl+Shift+Z");
    expect(formatChord("?", "mac")).toBe("?");
    expect(formatChordCaps("mod+k", "mac")).toEqual(["⌘", "K"]);
    expect(formatChordCaps("mod+k", "other")).toEqual(["Ctrl+K"]);
  });

  it("maps Meta to mod on macOS and Control to mod elsewhere", () => {
    expect(normalizeKeyboardEvent({ key: "k", metaKey: true, ctrlKey: false, altKey: false, shiftKey: false }, "mac")).toBe(
      "mod+k"
    );
    expect(
      normalizeKeyboardEvent({ key: "k", metaKey: false, ctrlKey: true, altKey: false, shiftKey: false }, "other")
    ).toBe("mod+k");
    // On Windows the physical Ctrl is mod; a Meta press is not a shortcut here.
    expect(
      normalizeKeyboardEvent({ key: "k", metaKey: true, ctrlKey: false, altKey: false, shiftKey: false }, "other")
    ).toBe("k");
  });

  it("resolves a live event to the declarative binding (platform-aware)", () => {
    expect(
      findKeyBinding({ key: "f", metaKey: false, ctrlKey: false, altKey: false, shiftKey: false }, "other")?.commandId
    ).toBe("view.fit");
    expect(
      findKeyBinding({ key: "k", metaKey: true, ctrlKey: false, altKey: false, shiftKey: false }, "mac")?.commandId
    ).toBe("help.palette");
    expect(
      findKeyBinding({ key: "K", metaKey: false, ctrlKey: true, altKey: false, shiftKey: false }, "other")?.commandId
    ).toBe("help.palette");
  });
});

describe("keys · reserved chords and conflicts", () => {
  it("documents the Chromium --app reserved chords and never binds them", () => {
    for (const chord of ["mod+w", "mod+n", "mod+t", "mod+q", "mod+m", "alt+f4", "f5", "f11", "mod+p"]) {
      expect(isReservedChord(chord), `${chord} must be reserved`).toBe(true);
      expect(getBindingForChord(chord), `${chord} must not be bound`).toBeNull();
    }
    expect(RESERVED_CHORDS.every((entry) => entry.reasonKey.startsWith("cmd.reserved."))).toBe(true);
    // The keymap table never contains a reserved chord.
    for (const binding of KEY_BINDINGS) expect(isReservedChord(binding.chord)).toBe(false);
  });

  it("has no ambiguous chords and passes the bootstrap validator", () => {
    expect(findKeymapConflicts()).toEqual([]);
    expect(() => assertKeymapValid()).not.toThrow();
    expect(Object.keys(KEYMAP).length).toBeGreaterThanOrEqual(25);
  });

  it("parses and canonicalizes chords deterministically", () => {
    expect(parseChord("Shift+Mod+Z")).toEqual({ key: "z", mod: true, ctrl: false, alt: false, shift: true });
    expect(canonicalizeChord("Shift+Mod+Z")).toBe("mod+shift+z");
    expect(canonicalizeChord("f1")).toBe("f1");
    expect(() => parseChord("mod+")).toThrow();
  });

  it("keeps the documented conflict decisions (F=fit, S=palette, X=section)", () => {
    const f = getBindingForChord("f");
    expect(f?.commandId).toBe("view.fit");
    // S (shell in some products) is the command palette; shell is ⇧S.
    expect(getBindingForChord("s")?.commandId).toBe("help.palette");
    expect(getBindingForChord("shift+s")?.commandId).toBe("model.shell");
    expect(getBindingForChord("x")?.commandId).toBe("view.section.toggle");
    expect(getBindingForChord("shift+e")?.commandId).toBe("deliver.drawing");
    expect(getBindingForChord("f1")?.commandId).toBe("help.shortcuts");
    expect(getBindingForChord("?")?.commandId).toBe("help.shortcuts");
  });
});
