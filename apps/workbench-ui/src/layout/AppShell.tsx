/**
 * AETHER-CAD · Application shell (WP-G1) — pure orchestration
 * ============================================================================
 * The 212-line legacy `App.tsx` is replaced by this skeleton (plan §4):
 *
 *   ┌ AppBar 26 ────────────────────────────────────────────────┐
 *   │ brand · document · status pill · ⌘K · info · more         │
 *   ├ MenuBar 26 ───────────────────────────────────────────────┤
 *   │ 文件 编辑 视图 建模 检查 交付 帮助                        │
 *   ├ CommandBar 44 / 26 ───────────────────────────────────────┤
 *   │ [建模][装配][检查][交付]  14 commands            ⌘⇧T      │
 *   ├─ left dock ─┬─ viewport (≥480×320) ─┬─ right dock ───────┤
 *   │ 280 (220–340)│   legacy Viewport3D    │ 320 (260–380)     │
 *   ├─ timeline drawer 88 / 200 / 22 ───────────────────────────┤
 *   ├ StatusBar 24 ─────────────────────────────────────────────┤
 *
 * Responsibilities:
 *  - hydrate + persist layout memory (`aether.ui.layout`) exactly once,
 *  - mirror density onto `<html data-density>`,
 *  - compute responsive dock states (clamp + auto-collapse below 960px; a
 *    manual expand overrides the auto collapse for the session),
 *  - own the dock/timeline/viewport composition. Every dock body is a
 *    `PanelSlotHost`, so G4/G5 register panels without touching this file.
 *
 * The centre viewport is mounted through the Lead-owned integration module
 * (`../integration/WorkbenchViewport`), which wraps the rewritten WP-G3 engine
 * and the WP-G2 command line. G1 stays independently runnable through that seam.
 * ============================================================================
 */
import { useEffect, useState } from "react";
import { WorkbenchViewport } from "../integration/WorkbenchViewport";
import { useUiStore } from "../store/uiStore";
import { AppBar } from "./AppBar";
import { CommandBar } from "./CommandBar";
import type { CommandBus } from "./commandBus";
import { MenuBar } from "./MenuBar";
import { SideDock } from "./PanelHost";
import { StatusBar } from "./StatusBar";
import { TimelineDrawer } from "./TimelineDrawer";
import { shouldAutoCollapseDocks } from "./shellMetrics";
import { useShellText } from "./shellStrings";
import { useDensityAttribute, useLayoutMemorySync } from "./useLayoutMemory";
import { useShellViewport } from "./useShellViewport";

/** Props for {@link AppShell}. */
export interface AppShellProps {
  /** Injected by `App`; absent during the G1→G2 gap. */
  readonly commandBus?: CommandBus;
}

/**
 * The workbench window skeleton.
 * `data-testid="app-shell"` carries the layout facts (`data-stage`,
 * `data-density`, collapsed flags) for DOM-level acceptance assertions.
 */
export function AppShell({ commandBus }: AppShellProps) {
  const text = useShellText();
  const viewport = useShellViewport();
  const [docksForcedOpen, setDocksForcedOpen] = useState(false);

  // Boot side effects: restore layout memory before first paint, then keep it
  // in sync; mirror density onto the document root.
  useLayoutMemorySync();
  useDensityAttribute();

  const stage = useUiStore((state) => state.stage);
  const density = useUiStore((state) => state.density);
  const leftCollapsed = useUiStore((state) => state.leftCollapsed);
  const rightCollapsed = useUiStore((state) => state.rightCollapsed);
  const bottomCollapsed = useUiStore((state) => state.bottomCollapsed);
  const setDockCollapsed = useUiStore((state) => state.setDockCollapsed);

  const autoCollapse = shouldAutoCollapseDocks(viewport.width);

  // A manual expand below the auto-collapse threshold wins for this session;
  // growing the window past the threshold re-arms the responsive rule.
  useEffect(() => {
    if (!autoCollapse && docksForcedOpen) setDocksForcedOpen(false);
  }, [autoCollapse, docksForcedOpen]);

  const effectiveLeftCollapsed = (leftCollapsed || autoCollapse) && !docksForcedOpen;
  const effectiveRightCollapsed = (rightCollapsed || autoCollapse) && !docksForcedOpen;

  const expandDock = (side: "left" | "right") => {
    setDocksForcedOpen(true);
    setDockCollapsed(side, false);
  };

  return (
    <div
      data-testid="app-shell"
      data-stage={stage}
      data-density={density}
      data-left-collapsed={effectiveLeftCollapsed ? "true" : "false"}
      data-right-collapsed={effectiveRightCollapsed ? "true" : "false"}
      data-timeline-collapsed={bottomCollapsed ? "true" : "false"}
      data-docks-auto-collapsed={autoCollapse ? "true" : "false"}
      className="flex h-screen w-screen flex-col overflow-hidden bg-canvas text-ink"
    >
      <AppBar commandBus={commandBus} />
      <MenuBar commandBus={commandBus} />
      <CommandBar commandBus={commandBus} />

      <div data-testid="workspace" className="flex min-h-0 min-w-0 flex-1 overflow-hidden">
        <SideDock
          side="left"
          collapsed={effectiveLeftCollapsed}
          autoCollapsed={autoCollapse && !docksForcedOpen}
          onExpand={() => expandDock("left")}
        />

        {/* The G3 viewport replaces the legacy component in the integration wave. */}
        <main
          data-testid="viewport-region"
          aria-label={text("viewport.aria")}
          className="relative min-h-[320px] min-w-[480px] flex-1 overflow-hidden bg-canvas"
        >
          <WorkbenchViewport />
        </main>

        <SideDock
          side="right"
          collapsed={effectiveRightCollapsed}
          autoCollapsed={autoCollapse && !docksForcedOpen}
          onExpand={() => expandDock("right")}
        />
      </div>

      <TimelineDrawer />
      <StatusBar />
    </div>
  );
}
