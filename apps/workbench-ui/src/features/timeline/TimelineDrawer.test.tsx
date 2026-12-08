import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { useCadStore, type CadStoreState } from "../../store/cadStore";
import {
  TIMELINE_HEIGHT_COLLAPSED,
  TIMELINE_HEIGHT_EXPANDED,
  resetTimelineUi,
  useTimelineStore,
} from "../../store/timelineStore";
import { makeTreeSteps } from "../tree/fixtures";
import { TimelineDrawer } from "./TimelineDrawer";
import { TimelineSlotPanel } from "./TimelineSlotPanel";
import { timelineCommandApi } from "./commandHost";
import { getPanels, registerPanel, resetPanelRegistry } from "../../layout/panelApi";

function seedTimelineStore(overrides: Partial<CadStoreState> = {}): void {
  useCadStore.setState({
    steps: makeTreeSteps(),
    activeStepIndex: 0,
    growthProgress: 0.5,
    isPlaying: false,
    playbackSpeed: 1,
    pendingBackendSync: false,
    mockMode: false,
    backendStatus: "offline",
    ...overrides,
  });
}

beforeEach(() => {
  resetTimelineUi();
  seedTimelineStore();
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("TimelineDrawer · expanded layout", () => {
  it("renders step chips, transport, counter and the honesty note", () => {
    render(<TimelineDrawer />);

    const drawer = screen.getByTestId("timeline-drawer");
    expect(drawer.style.height).toBe(`${TIMELINE_HEIGHT_EXPANDED}px`);
    expect(screen.getAllByTestId("timeline-chip")).toHaveLength(3);
    expect(screen.getByTestId("timeline-count").textContent).toContain("第 1 / 3 步");
    expect(screen.queryByTestId("timeline-prev")?.hasAttribute("disabled")).toBe(true);

    const note = screen.getByTestId("timeline-honesty-note");
    expect(note.textContent).toContain("UI 播放");
    expect(note.getAttribute("title")).toContain("4D");
  });

  it("selects a step when a chip is clicked (R1 view rollback)", () => {
    render(<TimelineDrawer />);
    act(() => fireEvent.click(screen.getAllByTestId("timeline-chip")[2] as HTMLElement));
    expect(useCadStore.getState().activeStepIndex).toBe(2);
    expect(screen.getAllByTestId("timeline-chip")[2]?.getAttribute("aria-current")).toBe("step");
  });
});

describe("TimelineDrawer · keyboard control", () => {
  it("steps with ←/→ and jumps with Home/End", () => {
    render(<TimelineDrawer />, { container: document.body });
    act(() => fireEvent.keyDown(window, { key: "ArrowRight" }));
    expect(useCadStore.getState().activeStepIndex).toBe(1);
    act(() => fireEvent.keyDown(window, { key: "End" }));
    expect(useCadStore.getState().activeStepIndex).toBe(2);
    act(() => fireEvent.keyDown(window, { key: "ArrowLeft" }));
    expect(useCadStore.getState().activeStepIndex).toBe(1);
    act(() => fireEvent.keyDown(window, { key: "Home" }));
    expect(useCadStore.getState().activeStepIndex).toBe(0);
  });

  it("toggles playback with Space and ignores Space inside editable fields", () => {
    render(<TimelineDrawer />);

    fireEvent.keyDown(window, { key: " " });
    expect(useCadStore.getState().isPlaying).toBe(true);
    fireEvent.keyDown(window, { key: " " });
    expect(useCadStore.getState().isPlaying).toBe(false);

    const textarea = document.createElement("textarea");
    document.body.appendChild(textarea);
    fireEvent.keyDown(textarea, { key: " " });
    expect(useCadStore.getState().isPlaying).toBe(false);
    textarea.remove();
  });

  it("ignores playback keys when a modifier is held", () => {
    render(<TimelineDrawer />);
    fireEvent.keyDown(window, { key: "ArrowRight", ctrlKey: true });
    expect(useCadStore.getState().activeStepIndex).toBe(0);
  });
});

describe("TimelineDrawer · playback controls and exports", () => {
  it("toggles playback from the transport button and changes speed", () => {
    render(<TimelineDrawer />);
    fireEvent.click(screen.getByTestId("timeline-play"));
    expect(useCadStore.getState().isPlaying).toBe(true);

    const twoTimes = screen.getByRole("radio", { name: "2×" });
    fireEvent.click(twoTimes);
    expect(useCadStore.getState().playbackSpeed).toBe(2);
  });

  it("steps with the prev/next buttons and drives the growth slider", () => {
    seedTimelineStore({ activeStepIndex: 1 });
    render(<TimelineDrawer />);

    fireEvent.click(screen.getByTestId("timeline-next"));
    expect(useCadStore.getState().activeStepIndex).toBe(2);
    fireEvent.click(screen.getByTestId("timeline-prev"));
    expect(useCadStore.getState().activeStepIndex).toBe(1);

    const progress = screen.getByTestId("timeline-playback-progress");
    fireEvent.change(progress, { target: { value: "0.25" } });
    expect(useCadStore.getState().growthProgress).toBeCloseTo(0.25, 5);
  });

  it("keeps per-step export honestly disabled with a real reason", () => {
    render(<TimelineDrawer />);
    const wrapper = screen.getByTestId("timeline-export-step");
    expect(wrapper.getAttribute("title")).toContain("按步导出");
    const button = wrapper.querySelector("button") as HTMLButtonElement;
    expect(button.disabled).toBe(true);
    expect(wrapper.textContent).toContain("G6");
  });

  it("shows an empty track when the kernel has returned no snapshots", () => {
    seedTimelineStore({ steps: [], activeStepIndex: 0 });
    render(<TimelineDrawer />);
    expect(screen.getByTestId("timeline-steps-track").textContent).toContain("没有可回放的步骤");
    expect((screen.getByTestId("timeline-play") as HTMLButtonElement).disabled).toBe(true);
    expect(screen.getByTestId("timeline-count").textContent).toContain("第 1 / 0 步");
  });
});

describe("TimelineDrawer · collapse behaviour (88 → 22 px track strip)", () => {
  it("collapses to the 22px strip and expands again", () => {
    render(<TimelineDrawer />);

    fireEvent.click(screen.getByTestId("timeline-collapse"));
    const strip = screen.getByTestId("timeline-collapsed-bar");
    expect(strip.style.height).toBe(`${TIMELINE_HEIGHT_COLLAPSED}px`);
    expect(screen.queryByTestId("timeline-drawer")).toBeNull();
    expect(useTimelineStore.getState().collapsed).toBe(true);
    expect(window.localStorage.getItem("aether.timeline.collapsed")).toBe("1");

    fireEvent.click(strip);
    expect(screen.getByTestId("timeline-drawer")).toBeTruthy();
    expect(useTimelineStore.getState().collapsed).toBe(false);
  });

  it("keeps the step counter visible while collapsed", () => {
    seedTimelineStore({ activeStepIndex: 1 });
    useTimelineStore.setState({ collapsed: true });
    render(<TimelineDrawer />);
    expect(screen.getByTestId("timeline-collapsed-bar").textContent).toContain("2/3");
  });
});

describe("TimelineSlotPanel · embedded body for the G1 bottom dock", () => {
  it("renders one compact row without drawer chrome or a second collapse control", () => {
    render(<TimelineSlotPanel />);
    const body = screen.getByTestId("timeline-slot-panel");
    expect(body.getAttribute("data-embedded")).toBe("true");
    expect(screen.queryByTestId("timeline-drawer")).toBeNull();
    expect(screen.queryByTestId("timeline-collapse")).toBeNull();
    expect(screen.queryByTestId("timeline-collapsed-bar")).toBeNull();
    expect(screen.getAllByTestId("timeline-chip")).toHaveLength(3);
    expect(screen.getByTestId("timeline-play")).toBeTruthy();
    expect(body.style.height).toBe("");
  });

  it("registers as the bottom dock panel and keeps keyboard stepping", () => {
    const unregister = registerPanel("bottom", {
      id: "timeline.playback",
      title: "时间线",
      component: TimelineSlotPanel,
      order: 10,
    });
    try {
      expect(getPanels("bottom").map((panel) => panel.id)).toEqual(["timeline.playback"]);
      render(<TimelineSlotPanel />);
      fireEvent.keyDown(window, { key: "ArrowRight" });
      expect(useCadStore.getState().activeStepIndex).toBe(1);
    } finally {
      unregister();
      resetPanelRegistry();
    }
  });
});

describe("timelineCommandApi · G2 CommandHost.timeline adapter (stand-alone drawer)", () => {
  it("toggles the stand-alone drawer state through the frozen host shape", () => {
    render(<TimelineDrawer />);
    timelineCommandApi.toggleDrawer();
    expect(useTimelineStore.getState().collapsed).toBe(true);
    timelineCommandApi.setOpen(true);
    expect(useTimelineStore.getState().collapsed).toBe(false);
  });
});
