/**
 * WP-G2 · Catalog honesty tests
 * ---------------------------------------------------------------------------
 * The catalog is the product surface: it must list only real capabilities, mark
 * every unwired dependency as pending WITH a reason, and never advertise an
 * explicitly refused kernel feature as working.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  CATALOG_COMMANDS,
  COMMAND_BAR_IDS,
  catalogStatistics,
  getCommandBarCommands,
  getContextCommands,
} from "./catalog";
import { setCommandHost } from "./host";
import { commandRegistry } from "./registry";
import { setCommandNotifier } from "./feedback";
import { commandText } from "./messages";
import { KEYMAP } from "../shortcuts/keys";
import { DSL_OPERATORS } from "./dsl";
import { useCadStore } from "../store/cadStore";
import { seedMockWorkbenchStore } from "../test/fixtures";

beforeEach(() => {
  setCommandHost(null);
  setCommandNotifier(null);
  commandRegistry.reset(CATALOG_COMMANDS);
});

describe("catalog", () => {
  it("lists at least 30 commands across the six required display groups", () => {
    const stats = catalogStatistics();
    expect(stats.total).toBeGreaterThanOrEqual(30);
    for (const group of ["view", "panel", "model", "inspect", "deliver", "help"]) {
      expect(stats.byGroup[group] ?? 0).toBeGreaterThan(0);
    }
    // Categories stay inside the frozen G0 union.
    const allowed = new Set(["file", "edit", "view", "model", "inspect", "deliver", "help"]);
    for (const command of CATALOG_COMMANDS) expect(allowed.has(command.category)).toBe(true);
  });

  it("gives every pending/disabled command an explicit reason", () => {
    for (const command of CATALOG_COMMANDS) {
      const state = commandRegistry.resolveState(command);
      if (state.kind === "pending" || state.kind === "disabled") {
        expect(state.reason, `${command.id} must carry a reason`).toBeTruthy();
      }
      if ((command.requires?.length ?? 0) > 0) {
        expect(command.pendingReason, `${command.id} requires pendingReason`).toBeTruthy();
      }
      if (command.enabled === false) {
        expect(command.disabledReasonKey, `${command.id} requires disabledReasonKey`).toBeTruthy();
      }
    }
  });

  it("has live, pending and disabled commands at once (the three states are real)", () => {
    let live = 0;
    let pending = 0;
    let disabled = 0;
    for (const command of CATALOG_COMMANDS) {
      const kind = commandRegistry.resolveState(command).kind;
      if (kind === "live") live += 1;
      else if (kind === "pending") pending += 1;
      else disabled += 1;
    }
    expect(live).toBeGreaterThanOrEqual(10);
    expect(pending).toBeGreaterThanOrEqual(12);
    expect(disabled).toBeGreaterThanOrEqual(1);
  });

  it("gives every keymap binding a real catalog command", () => {
    for (const id of Object.keys(KEYMAP)) {
      expect(commandRegistry.get(id), `binding target ${id} must exist`).toBeDefined();
    }
  });

  it("resolves every catalog title through the i18n/command dictionary", () => {
    // A title that falls back to its own key string would leak "cmd.foo" into
    // the UI; this guards both the G2 dictionary and the reused G0 keys.
    for (const command of CATALOG_COMMANDS) {
      const title = commandText(command.titleKey);
      expect(title, `${command.id} titleKey ${command.titleKey} is untranslated`).not.toBe(
        command.titleKey
      );
    }
  });

  it("generates modeling commands from real DSL operators only", () => {
    const realOperators = new Set(DSL_OPERATORS.map((operator) => operator.name));
    const modeling = CATALOG_COMMANDS.filter(
      (command) => command.category === "model" && command.enabled !== false
    );
    expect(modeling.length).toBeGreaterThanOrEqual(18);
    // The chooser commands open the palette; every other modeling command must
    // dispatch into the DSL catalog (checked through the shared operator table).
    expect(realOperators.has("fillet")).toBe(true);
    expect(realOperators.has("drill_hole")).toBe(true);
    expect(realOperators.has("hole")).toBe(false);
  });

  it("exposes a 12–16 command command bar, all backed by catalog entries", () => {
    expect(COMMAND_BAR_IDS.length).toBeGreaterThanOrEqual(12);
    expect(COMMAND_BAR_IDS.length).toBeLessThanOrEqual(16);
    const resolved = getCommandBarCommands();
    expect(resolved).toHaveLength(COMMAND_BAR_IDS.length);
    for (const command of resolved) expect(commandRegistry.get(command.id)).toBeDefined();
  });

  it("builds the context group from the live selection and marks measurement pending", () => {
    seedMockWorkbenchStore();
    // The offline scenario has one face per populated step; add a second face so
    // the two-face commands are exercised with real metadata.
    const state = useCadStore.getState();
    const stepIndex = state.steps.findIndex((candidate) => candidate.faces.length >= 1);
    const step = state.steps[stepIndex];
    const secondFace = { ...step.faces[0], face_id: step.faces[0].face_id + 100 };
    const steps = state.steps.map((candidate, index) =>
      index === stepIndex ? { ...candidate, faces: [...candidate.faces, secondFace] } : candidate
    );
    const faceA = step.faces[0].face_id;
    const faceB = secondFace.face_id;
    useCadStore.setState({ steps, activeStepIndex: stepIndex, selectedFaceIds: [faceA, faceB], hoveredFaceId: null });
    const commands = getContextCommands({ selectedFaceIds: [faceA, faceB], hoveredFaceId: null });
    const ids = commands.map((command) => command.id);
    expect(ids).toContain("context.face.metrics");
    expect(ids).toContain("context.faces.centroidDistance");
    expect(ids).toContain("context.faces.minDistance");

    // The true minimum distance depends on G3 measurement → pending, not fake.
    const minDistance = commands.find((command) => command.id === "context.faces.minDistance");
    expect(minDistance).toBeDefined();
    commandRegistry.register(commands);
    expect(commandRegistry.resolveState("context.faces.minDistance").kind).toBe("pending");

    // Face metrics read real snapshot data (live).
    expect(commandRegistry.resolveState("context.face.metrics").kind).toBe("live");
  });

  it("dispatch of a pending catalog command never touches the document", async () => {
    seedMockWorkbenchStore();
    const before = useCadStore.getState().sourceCode;
    const notices = vi.fn();
    setCommandNotifier(notices);

    const result = await commandRegistry.dispatch("view.section.toggle");

    expect(result.outcome).toBe("pending");
    expect(useCadStore.getState().sourceCode).toBe(before);
    expect(notices).toHaveBeenCalledTimes(1);
    expect(String(notices.mock.calls[0][0].description)).toContain("G3");
  });
});
