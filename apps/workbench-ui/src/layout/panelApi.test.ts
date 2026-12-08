import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import {
  getPanel,
  getPanels,
  registerPanel,
  resetPanelRegistry,
  subscribePanels,
  useRegisteredPanels,
  type PanelRegistration,
} from "./panelApi";

function panel(id: string, order?: number): PanelRegistration {
  return {
    id,
    title: `panel-${id}`,
    component: () => null,
    ...(order === undefined ? {} : { order }),
  };
}

describe("panel registration API (frozen for G4/G5/G6)", () => {
  beforeEach(() => {
    resetPanelRegistry();
  });

  it("starts empty and publishes registered panels only inside their slot", () => {
    expect(getPanels("left")).toHaveLength(0);
    expect(getPanels("right")).toHaveLength(0);
    expect(getPanels("bottom")).toHaveLength(0);

    registerPanel("left", panel("tree"));
    expect(getPanels("left").map((entry) => entry.id)).toEqual(["tree"]);
    expect(getPanels("right")).toHaveLength(0);
    expect(getPanel("left", "tree")?.title).toBe("panel-tree");
  });

  it("orders by `order` then by id and keeps a stable snapshot identity", () => {
    registerPanel("left", panel("b", 20));
    registerPanel("left", panel("a", 10));
    registerPanel("left", panel("c", 20));

    const first = getPanels("left");
    expect(first.map((entry) => entry.id)).toEqual(["a", "b", "c"]);
    // Same frozen array until the registry mutates (useSyncExternalStore contract).
    expect(getPanels("left")).toBe(first);

    registerPanel("left", panel("d", 30));
    expect(getPanels("left")).not.toBe(first);
    expect(first.map((entry) => entry.id)).toEqual(["a", "b", "c"]);
  });

  it("normalizes the frozen PanelSlot fields", () => {
    registerPanel("left", panel("tree", 5));
    const registered = getPanel("left", "tree")!;
    expect(registered.slot).toBe("left");
    expect(registered.order).toBe(5);
    expect(registered.persistKey).toBe("panel.tree");
    expect(registered.collapsible).toBe(false);
    expect(registered.defaultSizePx).toBe(0);
    expect(typeof registered.render).toBe("function");
  });

  it("replaces a duplicate id and ignores the superseded unsubscribe callback", () => {
    const unregisterOld = registerPanel("left", panel("tree"));
    const unregisterNew = registerPanel("left", { ...panel("tree"), title: "new-title" });
    expect(getPanels("left")).toHaveLength(1);
    expect(getPanel("left", "tree")?.title).toBe("new-title");

    // A stale callback must not remove the newer registration.
    unregisterOld();
    expect(getPanels("left")).toHaveLength(1);
    unregisterNew();
    expect(getPanels("left")).toHaveLength(0);
    // Unregister is idempotent.
    unregisterNew();
    expect(getPanels("left")).toHaveLength(0);
  });

  it("notifies subscribers on every mutation and supports reset", () => {
    let notifications = 0;
    const unsubscribe = subscribePanels(() => {
      notifications += 1;
    });

    const unregister = registerPanel("bottom", panel("timeline"));
    expect(notifications).toBe(1);
    unregister();
    expect(notifications).toBe(2);
    expect(getPanels("bottom")).toHaveLength(0);

    unsubscribe();
    resetPanelRegistry();
    expect(notifications).toBe(2);
  });

  it("rejects malformed registrations loudly instead of silently dropping panels", () => {
    expect(() => registerPanel("left", { ...panel("") })).toThrow(/non-empty id/);
    expect(() =>
      registerPanel("left", { id: "x", title: "x", component: undefined as never })
    ).toThrow(/requires a component/);
  });

  it("drives the useRegisteredPanels hook", () => {
    const { result } = renderHook(() => useRegisteredPanels("right"));
    expect(result.current).toHaveLength(0);

    let unregister: () => void = () => {};
    act(() => {
      unregister = registerPanel("right", panel("inspector"));
    });
    expect(result.current.map((entry) => entry.id)).toEqual(["inspector"]);

    act(() => {
      unregister();
    });
    expect(result.current).toHaveLength(0);
  });
});
