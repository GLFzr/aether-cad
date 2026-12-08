import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { useCadStore } from "../../store/cadStore";
import {
  getSpanFocus,
  publishCursorLine,
  resetSpanLinkForTests,
} from "../editor/spanLink";
import { FeatureTreePanel } from "./FeatureTreePanel";
import { FeatureTreeSlotPanel } from "./FeatureTreeSlotPanel";
import { focusFeatureTreeFilter, getFeatureTreeFilterController } from "./filterApi";
import { getPanels, registerPanel, resetPanelRegistry } from "../../layout/panelApi";
import {
  TREE_TEST_SOURCE,
  lineEndByte,
  makeTreeSteps,
  seedTreeStore,
} from "./fixtures";

beforeEach(() => {
  resetSpanLinkForTests();
  seedTreeStore({ activeStepIndex: 0 });
});

describe("FeatureTreePanel · rows, base group and honest read-only toolbar", () => {
  it("renders one row per snapshot plus the static datum group", () => {
    render(<FeatureTreePanel />);

    expect(screen.getByText("设计历史")).toBeTruthy();
    expect(screen.getAllByTestId("tree-row")).toHaveLength(3);
    expect(screen.getByTestId("tree-base-group")).toBeTruthy();
    expect(screen.getAllByTestId("tree-base-node")).toHaveLength(4);
    expect(screen.getByTestId("tree-filter")).toBeTruthy();
  });

  it("shows ordinal / name / line / volume delta and a status pill per row", () => {
    render(<FeatureTreePanel />);
    const rows = screen.getAllByTestId("tree-row");

    expect(rows[0]?.textContent).toContain("box_a");
    expect(rows[0]?.textContent).toContain("L3");
    expect(rows[0]?.textContent).toContain("+100 cm³");
    expect(rows[0]?.getAttribute("data-status")).toBe("live");

    const pill = within(rows[1] as HTMLElement).getByTestId("status-pill");
    expect(pill.getAttribute("data-status")).toBe("live");
    expect(pill.textContent).toContain("正常");
  });

  it("marks the active row and the rows after the rollback point", () => {
    render(<FeatureTreePanel />);
    const rows = screen.getAllByTestId("tree-row");
    expect(rows[0]?.getAttribute("data-active")).toBe("true");
    expect(rows[1]?.getAttribute("data-after-rollback")).toBe("true");
    expect(rows[2]?.getAttribute("data-after-rollback")).toBe("true");
    expect(rows[0]?.getAttribute("aria-current")).toBe("step");
  });

  it("renders editing actions disabled with a visible pending reason", () => {
    render(<FeatureTreePanel />);

    expect(screen.getByTestId("tree-readonly-badge").textContent).toContain("只读");
    expect(screen.getByTestId("tree-readonly-note").textContent).toContain("编辑功能未开放");
    for (const action of ["add", "rename", "suppress", "delete"]) {
      const button = screen.getByTestId(`tree-action-${action}`) as HTMLButtonElement;
      expect(button.disabled).toBe(true);
      expect(button.title).toContain("尚未开放");
    }
  });

  it("collapses and expands the datum group", () => {
    render(<FeatureTreePanel />);
    const toggle = screen.getByTestId("tree-base-toggle");
    expect(toggle.getAttribute("aria-expanded")).toBe("true");

    act(() => fireEvent.click(toggle));
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryAllByTestId("tree-base-node")).toHaveLength(0);

    act(() => fireEvent.click(toggle));
    expect(screen.getAllByTestId("tree-base-node")).toHaveLength(4);
  });
});

describe("FeatureTreePanel · linkage", () => {
  it("clicking a row sets activeStepIndex and focuses the source span", () => {
    const onStepActivate = vi.fn();
    render(<FeatureTreePanel onStepActivate={onStepActivate} />);

    act(() => fireEvent.click(screen.getAllByTestId("tree-row")[1] as HTMLElement));

    expect(useCadStore.getState().activeStepIndex).toBe(1);
    expect(getSpanFocus()?.span.startLine).toBe(4);
    expect(getSpanFocus()?.span.endLine).toBe(4);
    expect(onStepActivate).toHaveBeenCalledTimes(1);
    expect(onStepActivate.mock.calls[0]?.[0]?.feature_name).toBe("fillet_b");
  });

  it("highlights the row that owns the editor caret", () => {
    render(<FeatureTreePanel />);
    act(() => publishCursorLine(4));
    const rows = screen.getAllByTestId("tree-row");
    expect(rows[1]?.getAttribute("data-cursor")).toBe("true");
    expect(rows[0]?.getAttribute("data-cursor")).toBeNull();
  });

  it("navigates the rollback slider with the keyboard (R1 view rollback)", () => {
    render(<FeatureTreePanel />);
    // The bar moves with the active row (inline at the rollback point), so the
    // node is re-queried after each activation.
    act(() => fireEvent.keyDown(screen.getByTestId("rollback-track"), { key: "ArrowRight" }));
    expect(useCadStore.getState().activeStepIndex).toBe(1);
    act(() => fireEvent.keyDown(screen.getByTestId("rollback-track"), { key: "End" }));
    expect(useCadStore.getState().activeStepIndex).toBe(2);
    act(() => fireEvent.keyDown(screen.getByTestId("rollback-track"), { key: "Home" }));
    expect(useCadStore.getState().activeStepIndex).toBe(0);
    expect(screen.getByTestId("rollback-track").getAttribute("aria-valuenow")).toBe("0");
  });
});

describe("FeatureTreePanel · filter and empty states", () => {
  it("filters rows and offers a way to clear the filter", () => {
    render(<FeatureTreePanel />);
    const input = screen.getByTestId("tree-filter");

    act(() => fireEvent.change(input, { target: { value: "fillet" } }));
    expect(screen.getAllByTestId("tree-row")).toHaveLength(1);

    act(() => fireEvent.change(input, { target: { value: "zzz" } }));
    expect(screen.getByTestId("tree-filter-empty")).toBeTruthy();

    act(() => fireEvent.click(screen.getByTestId("tree-filter-clear")));
    expect(screen.getAllByTestId("tree-row")).toHaveLength(3);
  });

  it("shows an empty state with only actions that really exist", () => {
    seedTreeStore({ steps: [], activeStepIndex: 0, source: "" });
    render(<FeatureTreePanel />);

    expect(screen.getByTestId("tree-empty")).toBeTruthy();
    const loadMock = screen.getByTestId("tree-empty-load-mock") as HTMLButtonElement;
    expect(loadMock.disabled).toBe(true);
    expect(loadMock.title).toContain("VITE_USE_MOCK");
    const openFile = screen.getByTestId("tree-empty-open-file") as HTMLButtonElement;
    expect(openFile.disabled).toBe(true);
    expect(openFile.title).toContain("G6");
  });
});

describe("FeatureTreePanel · R2 preview rollback (real re-evaluation, document untouched)", () => {
  it("truncates, calls syncWithBackend and restores the chain on exit", async () => {
    const syncMock = vi.fn(async (overrideSource?: string) => {
      void overrideSource;
      useCadStore.setState({
        steps: makeTreeSteps().slice(0, 1),
        lastError: null,
        backendStatus: "live",
        pendingBackendSync: false,
        geometryRevision: 1,
      });
    });
    useCadStore.setState({ syncWithBackend: syncMock });

    render(<FeatureTreePanel />);
    const previewButton = screen.getByTestId("rollback-preview") as HTMLButtonElement;
    expect(previewButton.disabled).toBe(false);

    await act(async () => {
      fireEvent.click(previewButton);
      await Promise.resolve();
    });

    expect(syncMock).toHaveBeenCalledTimes(1);
    const sentSource = syncMock.mock.calls[0]?.[0] as string;
    expect(sentSource).toBe(TREE_TEST_SOURCE.slice(0, lineEndByte(TREE_TEST_SOURCE, 3)));
    // The document is never rewritten: the editor still shows the full source.
    expect(useCadStore.getState().sourceCode).toBe(TREE_TEST_SOURCE);

    const banner = screen.getByTestId("preview-banner");
    expect(banner.getAttribute("data-status")).toBe("active");
    expect(banner.textContent).toContain("预览中（未修改文档）");

    act(() => fireEvent.click(screen.getByTestId("preview-exit")));
    expect(useCadStore.getState().steps).toHaveLength(3);
    expect(useCadStore.getState().activeStepIndex).toBe(0);
    expect(useCadStore.getState().sourceCode).toBe(TREE_TEST_SOURCE);
    expect(screen.queryByTestId("preview-banner")).toBeNull();
  });

  it("keeps the original chain and reports the kernel error when the preview fails", async () => {
    const syncMock = vi.fn(async () => {
      useCadStore.setState({
        lastError: "Syntax error at 4:3: expected ')'",
        backendStatus: "error",
        pendingBackendSync: false,
      });
    });
    useCadStore.setState({ syncWithBackend: syncMock });

    render(<FeatureTreePanel />);
    await act(async () => {
      fireEvent.click(screen.getByTestId("rollback-preview"));
      await Promise.resolve();
    });

    const banner = screen.getByTestId("preview-banner");
    expect(banner.getAttribute("data-status")).toBe("error");
    expect(banner.textContent).toContain("预览失败");
    expect(banner.textContent).toContain("Syntax error");
    expect(useCadStore.getState().steps).toHaveLength(3);
    expect(useCadStore.getState().sourceCode).toBe(TREE_TEST_SOURCE);
  });

  it("disables the preview at the last step instead of faking a no-op", () => {
    seedTreeStore({ activeStepIndex: 2 });
    render(<FeatureTreePanel />);
    const previewButton = screen.getByTestId("rollback-preview") as HTMLButtonElement;
    expect(previewButton.disabled).toBe(true);
    expect(screen.getByTestId("rollback-preview-reason").textContent).toContain("最后一步");
  });
});

describe("FeatureTreePanel · status badges", () => {
  it("shows 自愈 for healing warnings and 不可核验 for unverifiable fillets", () => {
    seedTreeStore({
      activeStepIndex: 0,
      steps: makeTreeSteps(TREE_TEST_SOURCE, { healing: true }),
    });
    const { unmount } = render(<FeatureTreePanel />);
    expect(screen.getAllByTestId("tree-row")[1]?.getAttribute("data-status")).toBe("degraded");
    expect(screen.getByTestId("tree-count-degraded").textContent).toContain("降级 1");
    unmount();

    seedTreeStore({
      activeStepIndex: 0,
      steps: makeTreeSteps(TREE_TEST_SOURCE, { filletUnverifiable: true }),
    });
    render(<FeatureTreePanel />);
    expect(screen.getAllByTestId("tree-row")[1]?.getAttribute("data-status")).toBe("unknown");
    expect(screen.getByTestId("tree-count-unknown").textContent).toContain("未结算 1");
  });

  it("marks non-watertight snapshots with a shape, not only a colour", () => {
    seedTreeStore({
      activeStepIndex: 0,
      steps: makeTreeSteps(TREE_TEST_SOURCE, { nonWatertight: true }),
    });
    render(<FeatureTreePanel />);
    expect(screen.getAllByTestId("tree-row-nonwatertight")).toHaveLength(1);
    expect(screen.getByTestId("tree-count-nonwatertight").textContent).toContain("非水密 1");
  });
});

describe("FeatureTreeSlotPanel · G1 panelApi integration", () => {
  it("renders bare (shell owns the single title row) and registers in the left dock", () => {
    const unregister = registerPanel("left", {
      id: "tree.feature",
      title: "设计历史",
      component: FeatureTreeSlotPanel,
      order: 10,
    });
    try {
      expect(getPanels("left").map((panel) => panel.id)).toEqual(["tree.feature"]);
      render(<FeatureTreeSlotPanel />);
      expect(screen.getAllByTestId("tree-row")).toHaveLength(3);
      expect(screen.getByTestId("tree-toolbar")).toBeTruthy();
      // No second Panel chrome: the shell renders the only title row.
      expect(screen.queryByTestId("panel")).toBeNull();
    } finally {
      unregister();
      resetPanelRegistry();
    }
  });
});

describe("feature-tree filter bridge (G1 title-row button seam)", () => {
  it("focuses the filter input and clears text through the frozen API", () => {
    render(<FeatureTreePanel />);
    expect(focusFeatureTreeFilter()).toBe(true);
    expect(document.activeElement).toBe(screen.getByTestId("tree-filter"));

    act(() => fireEvent.change(screen.getByTestId("tree-filter"), { target: { value: "fillet" } }));
    expect(getFeatureTreeFilterController()?.hasFilter?.()).toBe(true);
    act(() => getFeatureTreeFilterController()?.clear?.());
    expect(screen.getByTestId("tree-filter")).toHaveProperty("value", "");
  });
});

describe("FeatureTreePanel · failed evaluation node (G4 review P1-4)", () => {
  it("renders an explicit failure node with retry and rollback to the last good step", () => {
    const syncMock = vi.fn(async () => undefined);
    seedTreeStore({ activeStepIndex: 0 });
    useCadStore.setState({
      lastError: "Syntax error at 2:5: unexpected token",
      syncWithBackend: syncMock as never,
    });
    render(<FeatureTreePanel />);

    const node = screen.getByTestId("tree-failure-node");
    expect(node.textContent).toContain("未建成");
    expect(screen.getByTestId("tree-failure-message").textContent).toContain("Syntax error");

    fireEvent.click(screen.getByTestId("tree-failure-retry"));
    expect(syncMock).toHaveBeenCalledTimes(1);

    const steps = useCadStore.getState().steps;
    fireEvent.click(screen.getByTestId("tree-failure-rollback"));
    expect(useCadStore.getState().activeStepIndex).toBe(steps.length - 1);

    useCadStore.setState({ lastError: null });
  });
});
