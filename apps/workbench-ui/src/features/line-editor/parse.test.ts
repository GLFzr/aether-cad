/**
 * WP-G2 · Viewport command-line parsing/completion tests
 */
import { describe, expect, it } from "vitest";

import {
  LINE_MODES,
  getLineCompletions,
  parseLine,
  type LineCompletionData,
} from "./parse";

const COMPLETION_DATA: LineCompletionData = {
  modeNames: LINE_MODES.map((mode) => mode.name),
  commandTokens: ["view.fit", "view.section.toggle", "deliver.export.stp"],
  dslOperators: ["box", "fillet", "drill_hole"],
  paramsForOperator: (operator) => (operator === "fillet" ? ["target", "radius"] : operator === "box" ? ["dx", "dy", "dz"] : []),
};

describe("parseLine", () => {
  it("maps mode commands to registry command ids", () => {
    expect(parseLine("style shaded")).toEqual({
      kind: "dispatch",
      commandId: "view.display.shaded",
      echo: "style shaded",
    });
    expect(parseLine("section on")).toMatchObject({ kind: "dispatch", commandId: "view.section.on" });
    expect(parseLine("section flip")).toMatchObject({ kind: "dispatch", commandId: "view.section.flip" });
    expect(parseLine("units mm")).toMatchObject({ kind: "dispatch", commandId: "view.units.mm" });
    expect(parseLine("filter face")).toMatchObject({ kind: "dispatch", commandId: "view.filter.face" });
    expect(parseLine("view iso")).toMatchObject({ kind: "dispatch", commandId: "view.iso" });
    expect(parseLine("fit")).toMatchObject({ kind: "dispatch", commandId: "view.fit" });
  });

  it("toggles when the mode is typed alone", () => {
    expect(parseLine("section")).toMatchObject({ kind: "dispatch", commandId: "view.section.toggle" });
    expect(parseLine("style")).toMatchObject({ kind: "dispatch", commandId: "view.display.cycle" });
  });

  it("treats a real operator call as DSL direct write", () => {
    expect(parseLine("fillet(radius = 3mm)")).toMatchObject({
      kind: "dsl",
      operator: "fillet",
      text: "fillet(radius = 3mm)",
    });
    // Even unknown operators are routed to the DSL planner (which refuses them
    // with a suggestion) instead of being reported as unknown commands.
    expect(parseLine("hole(center = [1mm, 2mm, 0mm])")).toMatchObject({ kind: "dsl", operator: "hole" });
  });

  it("reports errors honestly", () => {
    expect(parseLine("")).toEqual({ kind: "empty" });
    expect(parseLine("nonsense")).toMatchObject({ kind: "error", messageKey: "cmd.line.unknownCommand" });
    expect(parseLine("section sideways")).toMatchObject({ kind: "error", messageKey: "cmd.line.paramPrompt" });
    expect(parseLine("units")).toMatchObject({ kind: "error", messageKey: "cmd.line.paramPrompt" });
  });
});

describe("getLineCompletions", () => {
  it("completes command names from the first token", () => {
    const result = getLineCompletions("fi", COMPLETION_DATA);
    expect(result.candidates).toContain("fillet(");
    const fit = getLineCompletions("view.f", COMPLETION_DATA);
    expect(fit.candidates).toContain("view.fit");
  });

  it("completes mode values", () => {
    const result = getLineCompletions("section o", COMPLETION_DATA);
    expect(result.candidates).toEqual(["section on", "section off"]);
    const style = getLineCompletions("style w", COMPLETION_DATA);
    expect(style.candidates).toEqual(["style wire"]);
  });

  it("completes DSL parameter names inside a call", () => {
    const result = getLineCompletions("fillet(ra", COMPLETION_DATA);
    expect(result.candidates).toEqual(["fillet(radius = "]);
    const second = getLineCompletions("fillet(target = edges(convex), ra", COMPLETION_DATA);
    expect(second.candidates).toEqual(["fillet(target = edges(convex), radius = "]);
  });

  it("returns nothing for contexts it cannot complete", () => {
    expect(getLineCompletions("fillet(radius = 2mm)", COMPLETION_DATA).candidates).toEqual([]);
    expect(getLineCompletions("some unknown words here", COMPLETION_DATA).candidates).toEqual([]);
  });
});
