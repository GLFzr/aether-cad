/**
 * AETHER-CAD · Panel host + side docks (WP-G1)
 * ============================================================================
 * `PanelSlotHost` turns the frozen `panelApi` registry into pixels:
 *
 *   0 panels → `EmptyState` that names the owning feature wave ("G4 接入后…"),
 *   1 panel  → the panel renders bare (the dock owns the single title row,
 *              03 §1.5 forbids nested title/subtitle bars),
 *   2+ panels→ G0 `Tabs` + `TabPanel` inside the dock body.
 *
 * `SideDock` is the resizable, collapsible left/right dock:
 *   - width from layout memory, clamped by `clampDockWidth` (03 §1.4),
 *   - drag / keyboard resize via G0 `ResizablePanel` (size stays external),
 *   - collapsed → 28px rail keeping the expander keyboard-reachable
 *     (the plan's "0px + 3px drag strip" would strand keyboard users; the
 *     deviation is recorded in the WP-G1 REPORT §2),
 *   - inspector (right) is OPAQUE (`chrome`), source list (left) may be the
 *     functional-layer glass surface (`regular`) per the two-layer model.
 * ============================================================================
 */
import { useState } from "react";
import {
  ListTree,
  PanelLeft,
  PanelLeftClose,
  PanelRight,
  PanelRightClose,
  RefreshCw,
  Search,
  SlidersHorizontal,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import {
  EmptyState,
  IconButton,
  Panel,
  ResizablePanel,
  Tabs,
  TabPanel,
  cn,
} from "../components/primitives";
import { useT } from "../i18n";
import { useUiStore } from "../store/uiStore";
import { resolveIcon } from "./iconRegistry";
import { useRegisteredPanels, type RegisteredPanel } from "./panelApi";
import { SHELL_METRICS, clampDockWidth, type DockSide } from "./shellMetrics";
import { useShellText } from "./shellStrings";
import { useShellViewport } from "./useShellViewport";
import type { PanelSlotId } from "../design/contracts";

/** Props for {@link PanelSlotHost}. */
export interface PanelSlotHostProps {
  readonly slot: PanelSlotId;
  /** Empty-state title naming the owning wave. */
  readonly emptyTitle: string;
  readonly emptyDescription: string;
  readonly emptyIcon?: LucideIcon;
  readonly className?: string;
}

/** Resolve a registered panel's display title (i18n key preferred). */
function usePanelTitle(): (panel: RegisteredPanel) => string {
  const t = useT();
  return (panel: RegisteredPanel) => (panel.titleKey ? t(panel.titleKey) : panel.title);
}

/**
 * Registry-backed body of one dock slot. Exposes `data-testid="panel-slot-<slot>"`
 * with `data-count` and `data-panel-id` so tests can assert registration effects.
 */
export function PanelSlotHost({
  slot,
  emptyTitle,
  emptyDescription,
  emptyIcon,
  className,
}: PanelSlotHostProps) {
  const text = useShellText();
  const panels = useRegisteredPanels(slot);
  const panelTitle = usePanelTitle();
  const [activeId, setActiveId] = useState<string | null>(null);

  const firstId = panels[0]?.id ?? null;
  const resolvedActive = panels.some((panel) => panel.id === activeId) ? activeId : firstId;

  if (panels.length === 0) {
    return (
      <div
        data-testid={`panel-slot-${slot}`}
        data-count="0"
        className={cn("flex h-full min-h-0 items-center justify-center", className)}
      >
        <EmptyState compact icon={emptyIcon} title={emptyTitle} description={emptyDescription} />
      </div>
    );
  }

  if (panels.length === 1) {
    const panel = panels[0];
    return (
      <div
        data-testid={`panel-slot-${slot}`}
        data-count="1"
        data-panel-id={panel.id}
        className={cn("h-full min-h-0 flex-1 overflow-auto", className)}
      >
        {panel.render()}
      </div>
    );
  }

  return (
    <div
      data-testid={`panel-slot-${slot}`}
      data-count={String(panels.length)}
      data-panel-id={resolvedActive ?? undefined}
      className={cn("flex h-full min-h-0 flex-1 flex-col", className)}
    >
      <Tabs
        items={panels.map((panel) => ({
          id: panel.id,
          label: panelTitle(panel),
          icon: resolveIcon(panel.icon),
        }))}
        value={resolvedActive ?? ""}
        onChange={setActiveId}
        ariaLabel={text("panel.registeredAria")}
        idBase={`slot-${slot}`}
        size="sm"
      />
      {panels.map((panel) => (
        <TabPanel
          key={panel.id}
          id={panel.id}
          activeId={resolvedActive ?? ""}
          idBase={`slot-${slot}`}
          ariaLabel={panelTitle(panel)}
          className="p-2"
        >
          {panel.render()}
        </TabPanel>
      ))}
    </div>
  );
}

/** Props for {@link SideDock}. */
export interface SideDockProps {
  readonly side: DockSide;
  /** Effective collapsed state (memory + responsive override computed by AppShell). */
  readonly collapsed: boolean;
  /** True when the current collapse comes from `shouldAutoCollapseDocks`. */
  readonly autoCollapsed?: boolean;
  /** Expand rail click (clears memory collapse and the responsive override). */
  readonly onExpand: () => void;
}

/** Dock title/i18n pair per side. */
function dockTitle(side: DockSide): { titleKey: string; icon: LucideIcon } {
  return side === "left"
    ? { titleKey: "inspect.tree", icon: ListTree }
    : { titleKey: "inspect.inspector", icon: SlidersHorizontal };
}

/**
 * Docked side panel: G0 `Panel` inside a G0 `ResizablePanel`.
 * Filter / refresh are honest placeholders: disabled with an explicit reason
 * ("G4 接入后启用") instead of looking functional.
 */
export function SideDock({ side, collapsed, autoCollapsed = false, onExpand }: SideDockProps) {
  const t = useT();
  const text = useShellText();
  const viewport = useShellViewport();

  const storedWidth = useUiStore((state) => (side === "left" ? state.leftWidth : state.rightWidth));
  const setDockWidth = useUiStore((state) => state.setDockWidth);
  const setDockCollapsed = useUiStore((state) => state.setDockCollapsed);

  const spec = side === "left" ? SHELL_METRICS.leftDock : SHELL_METRICS.rightDock;
  const width = collapsed ? SHELL_METRICS.dockRailWidth : clampDockWidth(side, storedWidth, viewport.width);
  const { titleKey, icon } = dockTitle(side);

  const collapseLabel = side === "left" ? text("panel.collapseLeft") : text("panel.collapseRight");
  const expandLabel = side === "left" ? text("panel.expandLeft") : text("panel.expandRight");

  if (collapsed) {
    const ExpandIcon = side === "left" ? PanelRight : PanelLeft;
    return (
      <div
        data-testid={`${side}-dock`}
        data-side={side}
        data-collapsed="true"
        data-auto-collapsed={autoCollapsed ? "true" : "false"}
        style={{ width }}
        className="mat-chrome relative z-chrome flex shrink-0 flex-col items-center border-separator pt-1"
      >
        <IconButton
          data-testid={`${side}-dock-expand`}
          icon={ExpandIcon}
          size="sm"
          label={expandLabel}
          aria-expanded={false}
          onClick={onExpand}
        />
      </div>
    );
  }

  const CollapseIcon = side === "left" ? PanelLeftClose : PanelRightClose;
  const emptyTitle = side === "left" ? text("panel.leftEmpty") : text("panel.rightEmpty");
  const emptyDescription =
    side === "left" ? text("panel.leftEmptyDesc") : text("panel.rightEmptyDesc");
  const emptyIcon = side === "left" ? ListTree : SlidersHorizontal;

  return (
    <div
      data-testid={`${side}-dock`}
      data-side={side}
      data-collapsed="false"
      className="relative z-chrome flex shrink-0 border-separator"
    >
      <ResizablePanel
        side={side}
        size={width}
        min={spec.minWidth}
        max={spec.maxWidth}
        defaultSize={spec.defaultWidth}
        onResize={(next) => setDockWidth(side, clampDockWidth(side, next, viewport.width))}
        onResizeEnd={(next) => setDockWidth(side, clampDockWidth(side, next, viewport.width))}
        ariaLabel={t("a11y.resizePanel")}
      >
        <Panel
          title={t(titleKey)}
          icon={icon}
          material={side === "left" ? "regular" : "chrome"}
          padded={false}
          className="h-full"
          bodyClassName="flex min-h-0 flex-1 flex-col"
          actions={
            <>
              <IconButton
                data-testid={`${side}-dock-filter`}
                icon={Search}
                size="sm"
                label={text("panel.filter")}
                title={`${text("panel.filter")} · ${text("panel.filterPending")}`}
                disabled
              />
              <IconButton
                data-testid={`${side}-dock-refresh`}
                icon={RefreshCw}
                size="sm"
                label={text("panel.refresh")}
                title={`${text("panel.refresh")} · ${text("panel.refreshPending")}`}
                disabled
              />
              <IconButton
                data-testid={`${side}-dock-collapse`}
                icon={CollapseIcon}
                size="sm"
                label={collapseLabel}
                aria-expanded
                onClick={() => setDockCollapsed(side, true)}
              />
            </>
          }
        >
          <PanelSlotHost
            slot={side}
            emptyTitle={emptyTitle}
            emptyDescription={emptyDescription}
            emptyIcon={emptyIcon}
          />
        </Panel>
      </ResizablePanel>
    </div>
  );
}
