import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AppProviders } from "../components/AppProviders";
import { useCadStore } from "../store/cadStore";
import { resetUiStoreForTests, useUiStore } from "../store/uiStore";
import { AppShell, type AppShellProps } from "./AppShell";
import { DocumentName } from "./AppBar";
import { registerPanel, resetPanelRegistry } from "./panelApi";
import { LAYOUT_STORAGE_KEY, readLayoutMemory } from "./panelMemory";
import type { CommandBus } from "./commandBus";
import { seedMockWorkbenchStore } from "../test/fixtures";

// jsdom cannot create a WebGL context; the shell tests exercise chrome only.
vi.mock("../integration/WorkbenchViewport", () => ({ WorkbenchViewport: () => null }));

function Shell({ commandBus }: AppShellProps) {
  return (
    <AppProviders>
      <AppShell commandBus={commandBus} />
    </AppProviders>
  );
}

function renderShell(props: AppShellProps = {}) {
  return render(<Shell {...props} />);
}

function emptyWorkbenchState(): void {
  useCadStore.setState({
    sourceCode: "",
    parameters: [],
    steps: [],
    activeStepIndex: 0,
    mockMode: false,
    mockDataReady: true,
    backendStatus: "offline",
    backendUrl: "http://127.0.0.1:7878",
    selectedFaceIds: [],
    lastError: null,
    meshLoadError: null,
    anchorsSyncError: null,
    vlmReportMessage: null,
  });
}

function storedLayout() {
  return JSON.parse(window.localStorage.getItem(LAYOUT_STORAGE_KEY) ?? "null");
}

beforeEach(() => {
  window.localStorage.clear();
  resetUiStoreForTests();
  resetPanelRegistry();
  document.documentElement.removeAttribute("data-density");
  document.documentElement.removeAttribute("data-theme");
  seedMockWorkbenchStore();
});

afterEach(() => {
  resetPanelRegistry();
});

describe("AppShell skeleton (WP-G1)", () => {
  it("renders AppBar 26 / MenuBar 26 / CommandBar 44 / StatusBar 24 and the docks", () => {
    const { container } = renderShell();

    expect(screen.getByTestId("app-shell")).toBeTruthy();
    expect(screen.getByTestId("appbar").style.height).toBe("26px");
    expect(screen.getByTestId("menubar").style.height).toBe("26px");
    expect(screen.getByTestId("commandbar").style.height).toBe("44px");
    expect(screen.getByTestId("statusbar").style.height).toBe("24px");

    // Timeline drawer defaults to 88px through the G0 ResizablePanel.
    const timelinePanel = within(screen.getByTestId("timeline-drawer")).getByTestId(
      "resizable-panel"
    );
    expect(timelinePanel.style.height).toBe("88px");
    expect(screen.getByTestId("timeline-drawer").getAttribute("data-collapsed")).toBe("false");

    // Viewport minimum size contract (G-4: never below 480×320).
    const viewport = screen.getByTestId("viewport-region");
    expect(viewport.className).toContain("min-w-[480px]");
    expect(viewport.className).toContain("min-h-[320px]");

    // Left/right docks are open by default and expose their resize handles.
    expect(screen.getByTestId("left-dock").getAttribute("data-collapsed")).toBe("false");
    expect(screen.getByTestId("right-dock").getAttribute("data-collapsed")).toBe("false");
    expect(screen.getAllByTestId("resize-handle")).toHaveLength(3); // left, right, timeline
    expect(container.querySelector('[role="menubar"]')).toBeTruthy();
  });

  it("keeps unknowns as '—/未知' instead of fabricating zeros", () => {
    emptyWorkbenchState();
    renderShell();

    const statusbar = screen.getByTestId("statusbar");
    expect(statusbar.getAttribute("data-steps-known")).toBe("false");
    expect(statusbar.getAttribute("data-warnings-known")).toBe("false");
    expect(statusbar.getAttribute("data-watertight")).toBe("unknown");

    expect(screen.getByTestId("status-steps").textContent).toContain("步数 —");
    expect(screen.getByTestId("status-coordinates").textContent).toBe("X — Y — Z —");
    expect(screen.getByTestId("status-coordinates").getAttribute("data-known")).toBe("false");
    expect(screen.getByTestId("status-watertight").textContent).toContain("未知");
    expect(screen.getByTestId("status-warnings").textContent).toContain("警告 —");
    expect(screen.getByTestId("status-message").textContent).toContain("—");
    // Faces are a real (empty) selection set; edges have no channel at all.
    expect(screen.getByTestId("status-selection").textContent).toBe("0面 —边");
    expect(screen.getByTestId("status-selection").getAttribute("data-edges-known")).toBe("false");
  });

  it("derives real steps/selections when the store has data", () => {
    renderShell();
    // The mock scenario evaluates 4 steps; the store activates the last one.
    expect(screen.getByTestId("status-steps").textContent).toContain("4/4 步");
    expect(screen.getByTestId("status-watertight").getAttribute("data-state")).toBe("unknown"); // mock data must never read as a green watertight success (G1 review P1-2)
    expect(screen.getByTestId("status-warnings").textContent).toContain("警告 0");
  });

  it("keeps the MOCK DATA marker and never paints a mock backend as live/green", () => {
    renderShell();
    expect(screen.getByTestId("mock-data-badge").textContent).toBe("MOCK DATA");
    const mockPill = screen
      .getAllByTestId("status-pill")
      .find((pill) => pill.textContent?.includes("模拟数据"));
    expect(mockPill?.getAttribute("data-status")).toBe("unknown");
    // No measured latency ⇒ no invented "38ms" placeholder.
    expect(screen.queryByTestId("appbar-latency")).toBeNull();
  });

  it("renders honest empty states naming the owning wave", () => {
    renderShell();
    expect(screen.getByTestId("panel-slot-left").getAttribute("data-count")).toBe("0");
    expect(screen.getByTestId("panel-slot-right").getAttribute("data-count")).toBe("0");
    expect(screen.getByTestId("panel-slot-bottom").getAttribute("data-count")).toBe("0");
    expect(screen.getByText("还没有构造历史")).toBeTruthy();
    expect(screen.getByText("未选择对象")).toBeTruthy();
    expect(screen.getByText("还没有可回放的步骤")).toBeTruthy();
  });

  it("updates a dock slot when a panel is registered and reverts on unregister", () => {
    renderShell();
    expect(screen.getByTestId("panel-slot-left").getAttribute("data-count")).toBe("0");

    let unregister: () => void = () => {};
    act(() => {
      unregister = registerPanel("left", {
        id: "tree.test",
        title: "构造特征树",
        titleKey: "inspect.tree",
        icon: "ListTree",
        order: 10,
        component: () => <div data-testid="registered-tree">构造特征树</div>,
      });
    });

    expect(screen.getByTestId("panel-slot-left").getAttribute("data-count")).toBe("1");
    expect(screen.getByTestId("panel-slot-left").getAttribute("data-panel-id")).toBe("tree.test");
    expect(screen.getByTestId("registered-tree").textContent).toBe("构造特征树");

    act(() => unregister());
    expect(screen.getByTestId("panel-slot-left").getAttribute("data-count")).toBe("0");
    expect(screen.queryByTestId("registered-tree")).toBeNull();
    expect(screen.getByText("还没有构造历史")).toBeTruthy();
  });

  it("renders two registered panels in one dock as tabs", () => {
    renderShell();
    const first = () => <div data-testid="panel-a">A</div>;
    const second = () => <div data-testid="panel-b">B</div>;
    act(() => {
      registerPanel("right", { id: "inspector.test", title: "测试检查器", component: first });
      registerPanel("right", { id: "params.test", title: "测试参数", component: second });
    });

    expect(screen.getByTestId("panel-slot-right").getAttribute("data-count")).toBe("2");
    const tablist = within(screen.getByTestId("panel-slot-right")).getByRole("tablist");
    expect(tablist).toBeTruthy();
    expect(screen.getByRole("tab", { name: /测试检查器/ })).toBeTruthy();
    expect(screen.getByTestId("panel-a")).toBeTruthy();
    expect(screen.getByTestId("panel-b")).toBeTruthy(); // rendered but hidden (TabPanel)
    fireEvent.click(screen.getByRole("tab", { name: /测试参数/ }));
    expect(screen.getByRole("tab", { name: /测试参数/ }).getAttribute("aria-selected")).toBe(
      "true"
    );
  });

  it("remembers dock collapse in aether.ui.layout and restores it on the next mount", () => {
    const first = renderShell();
    fireEvent.click(screen.getByTestId("left-dock-collapse"));

    expect(screen.getByTestId("app-shell").getAttribute("data-left-collapsed")).toBe("true");
    expect(screen.getByTestId("left-dock").getAttribute("data-collapsed")).toBe("true");
    expect(storedLayout().leftCollapsed).toBe(true);
    expect(storedLayout().version).toBe(1);

    first.unmount();
    renderShell();
    expect(screen.getByTestId("left-dock").getAttribute("data-collapsed")).toBe("true");
    expect(screen.getByTestId("left-dock-expand")).toBeTruthy();

    fireEvent.click(screen.getByTestId("left-dock-expand"));
    expect(screen.getByTestId("left-dock").getAttribute("data-collapsed")).toBe("false");
    expect(storedLayout().leftCollapsed).toBe(false);
  });

  it("collapses the timeline to a 22px rail with a real step position and restores it", () => {
    renderShell();
    fireEvent.click(screen.getByTestId("timeline-collapse"));

    const drawer = screen.getByTestId("timeline-drawer");
    expect(drawer.getAttribute("data-collapsed")).toBe("true");
    expect(drawer.style.height).toBe("22px");
    const track = screen.getByTestId("timeline-track");
    expect(track.getAttribute("data-value")).toBe("100"); // 4/4 mock steps — real data
    expect(storedLayout().bottomCollapsed).toBe(true);

    fireEvent.click(screen.getByTestId("timeline-expand"));
    expect(screen.getByTestId("timeline-drawer").getAttribute("data-collapsed")).toBe("false");
    expect(storedLayout().bottomCollapsed).toBe(false);
  });

  it("switches work phase through the segmented control and persists it", () => {
    renderShell();
    expect(screen.getByTestId("app-shell").getAttribute("data-stage")).toBe("model");

    fireEvent.click(screen.getByRole("radio", { name: "检查" }));
    expect(useUiStore.getState().stage).toBe("inspect");
    expect(screen.getByTestId("app-shell").getAttribute("data-stage")).toBe("inspect");
    expect(screen.getByTestId("commandbar").getAttribute("data-stage")).toBe("inspect");
    expect(storedLayout().stage).toBe("inspect");
  });

  it("collapses the command bar to a 26px icon row and back to 44px", () => {
    renderShell();
    expect(screen.getByTestId("commandbar").style.height).toBe("44px");

    fireEvent.click(screen.getByTestId("commandbar-toggle"));
    expect(screen.getByTestId("commandbar").getAttribute("data-collapsed")).toBe("true");
    expect(screen.getByTestId("commandbar").style.height).toBe("26px");
    expect(storedLayout().commandBarCollapsed).toBe(true);

    fireEvent.click(screen.getByTestId("commandbar-toggle"));
    expect(screen.getByTestId("commandbar").style.height).toBe("44px");
    expect(storedLayout().commandBarCollapsed).toBe(false);
  });

  it("disables commands with the honest G2 reason until a bus is injected", () => {
    renderShell();
    const booleanButton = screen.getByTestId("command-model.boolean") as HTMLButtonElement;
    expect(booleanButton.disabled).toBe(true);
    expect(booleanButton.getAttribute("data-enabled")).toBe("false");
    expect(booleanButton.getAttribute("data-disabled-reason")).toContain("G2");
    expect(booleanButton.title).toContain("命令层将由 G2 接入");
    // 12–16 commands per 03 §2.1 C2.
    expect(document.querySelectorAll('[data-testid^="command-model."]').length).toBe(10);
    expect(document.querySelectorAll('[data-testid^="command-inspect."]').length).toBe(3);
    expect(document.querySelectorAll('[data-testid^="command-deliver."]').length).toBe(1);
  });

  it("lets an injected command bus decide enablement and receives run(id)", () => {
    const run = vi.fn();
    const commandBus: CommandBus = {
      run,
      canRun: (id) =>
        id === "model.fillet" ? { enabled: true } : { enabled: false, disabledReason: "未接线" },
    };
    renderShell({ commandBus });

    const fillet = screen.getByTestId("command-model.fillet") as HTMLButtonElement;
    expect(fillet.disabled).toBe(false);
    fireEvent.click(fillet);
    expect(run).toHaveBeenCalledWith("model.fillet");

    const booleanButton = screen.getByTestId("command-model.boolean") as HTMLButtonElement;
    expect(booleanButton.disabled).toBe(true);
    expect(booleanButton.getAttribute("data-disabled-reason")).toBe("未接线");
    expect(booleanButton.title).toContain("未接线");
  });

  it("routes ⌘K through command.palette.open when a bus exists", () => {
    const run = vi.fn();
    renderShell({ commandBus: { run } });
    fireEvent.click(screen.getByTestId("command-palette-button"));
    expect(run).toHaveBeenCalledWith("command.palette.open");
  });

  it("opens a menu, exposes disabled reasons and closes on Escape with focus restore", () => {
    renderShell();
    const trigger = screen.getByTestId("menubar-file");
    fireEvent.click(trigger);

    const menu = screen.getByRole("menu");
    expect(menu).toBeTruthy();
    const newItem = within(menu).getByRole("menuitem", { name: /新建/ }) as HTMLButtonElement;
    expect(newItem.disabled).toBe(true);
    expect(newItem.title).toContain("G2");

    fireEvent.keyDown(menu, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });

  it("switches theme and density from the AppBar more-menu and persists both", () => {
    renderShell();
    fireEvent.click(screen.getByTestId("appbar-more"));
    fireEvent.click(screen.getByRole("menuitemradio", { name: "深色" }));

    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.dataset.themeMode).toBe("dark");
    expect(window.localStorage.getItem("aether.theme")).toBe("dark");

    fireEvent.click(screen.getByTestId("appbar-more"));
    fireEvent.click(screen.getByRole("menuitemradio", { name: "常规" }));
    expect(document.documentElement.dataset.density).toBe("regular");
    expect(storedLayout().density).toBe("regular");
    expect(screen.getByTestId("appbar").getAttribute("data-density")).toBe("regular");
  });

  it("focuses the menu bar with Alt and moves between categories with arrows", () => {
    renderShell();
    fireEvent.keyDown(window, { key: "Alt" });
    const fileTrigger = screen.getByTestId("menubar-file");
    expect(document.activeElement).toBe(fileTrigger);

    fireEvent.keyDown(fileTrigger, { key: "ArrowRight" });
    expect(document.activeElement).toBe(screen.getByTestId("menubar-edit"));

    fireEvent.keyDown(screen.getByTestId("menubar-edit"), { key: "ArrowLeft" });
    expect(document.activeElement).toBe(fileTrigger);
  });

  it("shows real application info (mode + endpoint) in the info popover", () => {
    renderShell();
    fireEvent.click(screen.getByTestId("appbar-info"));
    const panel = screen.getByTestId("appbar-info-panel");
    expect(panel.textContent).toContain("mock");
    expect(panel.textContent).toContain("127.0.0.1:7878");
    expect(panel.textContent).toContain("离线参数化 CAD 工作台");
  });

  it("resizes a dock from the keyboard and writes the new width to memory", () => {
    renderShell();
    const handles = screen.getAllByTestId("resize-handle");
    const leftHandle = handles[0];
    expect(leftHandle.getAttribute("aria-orientation")).toBe("vertical");

    fireEvent.keyDown(leftHandle, { key: "ArrowLeft" });
    expect(storedLayout().leftWidth).toBe(220); // clamped to the dock minimum
    expect(useUiStore.getState().leftWidth).toBe(220);
  });

  it("labels every rendered button with an accessible name", () => {
    renderShell();
    const buttons = Array.from(document.querySelectorAll("button"));
    expect(buttons.length).toBeGreaterThan(20);
    const unlabelled = buttons.filter((button) => {
      const label = button.getAttribute("aria-label")?.trim();
      const text = (button.textContent ?? "").trim();
      const title = button.title.trim();
      return !label && text.length === 0 && title.length === 0;
    });
    expect(unlabelled.map((button) => button.outerHTML.slice(0, 140))).toEqual([]);
  });
});

describe("AppShell under StrictMode (main.tsx uses it)", () => {
  it("restores the remembered layout through the double render without clobbering storage", () => {
    window.localStorage.setItem(
      LAYOUT_STORAGE_KEY,
      JSON.stringify({
        version: 1,
        stage: "assemble",
        density: "regular",
        leftWidth: 240,
        rightWidth: 300,
        bottomHeight: 120,
        leftCollapsed: true,
        rightCollapsed: true,
        bottomCollapsed: true,
        commandBarCollapsed: true,
      })
    );

    render(
      <StrictMode>
        <Shell />
      </StrictMode>
    );

    expect(screen.getByTestId("app-shell").getAttribute("data-stage")).toBe("assemble");
    expect(screen.getByTestId("left-dock").getAttribute("data-collapsed")).toBe("true");
    expect(screen.getByTestId("right-dock").getAttribute("data-collapsed")).toBe("true");
    expect(screen.getByTestId("timeline-drawer").getAttribute("data-collapsed")).toBe("true");
    expect(screen.getByTestId("commandbar").getAttribute("data-collapsed")).toBe("true");
    // The remembered snapshot survives the StrictMode double mount unchanged.
    expect(readLayoutMemory().leftWidth).toBe(240);
    expect(readLayoutMemory().stage).toBe("assemble");
  });
});

describe("DocumentName reserved dirty state", () => {
  it("keeps the unsaved dot present but hidden until G4 wires the dirty flag", () => {
    const { rerender } = render(<DocumentName name="gbx45_housing.aether" />);
    const dot = screen.getByTestId("document-unsaved-dot");
    expect(dot.hidden).toBe(true);
    expect(screen.getByTestId("document-name").getAttribute("data-dirty")).toBe("false");

    rerender(<DocumentName name="gbx45_housing.aether" dirty />);
    expect(screen.getByTestId("document-unsaved-dot").hidden).toBe(false);
    expect(screen.getByTestId("document-name").getAttribute("data-dirty")).toBe("true");
  });
});

describe("layout recovery from storage (provided earlier)", () => {
  it("hydrates stage/density/widths from a hand-written snapshot", () => {
    window.localStorage.setItem(
      LAYOUT_STORAGE_KEY,
      JSON.stringify({
        version: 1,
        stage: "deliver",
        density: "regular",
        leftWidth: 260,
        rightWidth: 300,
        bottomHeight: 120,
        leftCollapsed: true,
        rightCollapsed: false,
        bottomCollapsed: false,
        commandBarCollapsed: false,
      })
    );

    renderShell();
    expect(screen.getByTestId("app-shell").getAttribute("data-stage")).toBe("deliver");
    expect(document.documentElement.dataset.density).toBe("regular");
    expect(screen.getByTestId("left-dock").getAttribute("data-collapsed")).toBe("true");
    expect(readLayoutMemory().leftWidth).toBe(260);
    expect(readLayoutMemory().bottomHeight).toBe(120);
  });
});
