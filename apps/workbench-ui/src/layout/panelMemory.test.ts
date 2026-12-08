import { describe, expect, it } from "vitest";
import {
  DEFAULT_LAYOUT_MEMORY,
  LAYOUT_STORAGE_KEY,
  layoutMemoryEquals,
  parseLayoutMemory,
  readLayoutMemory,
  serializeLayoutMemory,
  toLayoutMemory,
  writeLayoutMemory,
  type LayoutMemory,
  type LayoutStorage,
} from "./panelMemory";

/** Minimal in-memory storage stub (privacy-mode / test double). */
function createStorage(seed: Record<string, string> = {}): LayoutStorage & { values: Map<string, string> } {
  const values = new Map<string, string>(Object.entries(seed));
  return {
    values,
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => {
      values.set(key, value);
    },
  };
}

describe("layout memory (aether.ui.layout)", () => {
  it("returns the documented defaults when nothing was persisted", () => {
    const storage = createStorage();
    const memory = readLayoutMemory(storage);
    expect(memory).toEqual(DEFAULT_LAYOUT_MEMORY);
    expect(memory.stage).toBe("model");
    expect(memory.density).toBe("compact");
    expect(memory.leftWidth).toBe(280);
    expect(memory.rightWidth).toBe(320);
    expect(memory.bottomHeight).toBe(88);
    expect(memory.leftCollapsed).toBe(false);
    expect(memory.commandBarCollapsed).toBe(false);
  });

  it("round-trips every remembered field through the real storage key", () => {
    const storage = createStorage();
    const memory: LayoutMemory = {
      ...DEFAULT_LAYOUT_MEMORY,
      stage: "inspect",
      density: "regular",
      leftWidth: 300,
      rightWidth: 340,
      bottomHeight: 200,
      leftCollapsed: true,
      rightCollapsed: false,
      bottomCollapsed: true,
      commandBarCollapsed: true,
    };

    writeLayoutMemory(memory, storage);
    expect(storage.values.has(LAYOUT_STORAGE_KEY)).toBe(true);
    expect(readLayoutMemory(storage)).toEqual(memory);
    // Stable serialization order keeps storage diffs readable.
    expect(serializeLayoutMemory(memory).startsWith('{"version":1,"stage":"inspect"')).toBe(true);
  });

  it("survives corrupt JSON and repairs invalid fields field-by-field", () => {
    expect(parseLayoutMemory("{not json")).toEqual(DEFAULT_LAYOUT_MEMORY);
    expect(parseLayoutMemory("null")).toEqual(DEFAULT_LAYOUT_MEMORY);
    expect(parseLayoutMemory(JSON.stringify([1, 2, 3]))).toEqual(DEFAULT_LAYOUT_MEMORY);

    const repaired = parseLayoutMemory(
      JSON.stringify({
        stage: "teleport",
        density: "huge",
        leftWidth: 9999,
        rightWidth: -4,
        bottomHeight: 9999,
        leftCollapsed: "yes",
        rightCollapsed: true,
        commandBarCollapsed: 1,
      })
    );

    expect(repaired.stage).toBe("model");
    expect(repaired.density).toBe("compact");
    // Widths clamp to the dock spec, not to the corrupt values.
    expect(repaired.leftWidth).toBe(340);
    expect(repaired.rightWidth).toBe(260);
    expect(repaired.bottomHeight).toBe(240);
    expect(repaired.leftCollapsed).toBe(false);
    expect(repaired.rightCollapsed).toBe(true);
    expect(repaired.commandBarCollapsed).toBe(false);
  });

  it("projects UI-store fields onto the persisted snapshot without losing the version", () => {
    const source = {
      stage: "deliver" as const,
      density: "regular" as const,
      leftWidth: 240,
      rightWidth: 300,
      bottomHeight: 120,
      leftCollapsed: false,
      rightCollapsed: true,
      bottomCollapsed: false,
      commandBarCollapsed: false,
    };
    const memory = toLayoutMemory(source);
    expect(memory.version).toBe(1);
    expect(memory.stage).toBe("deliver");
    expect(memory.rightCollapsed).toBe(true);
    expect(layoutMemoryEquals(memory, DEFAULT_LAYOUT_MEMORY)).toBe(false);
    expect(layoutMemoryEquals(memory, { ...memory })).toBe(true);
  });
});
