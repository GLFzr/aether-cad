/**
 * AETHER-CAD · Timeline drawer (88px / 200px / 22px track) — WP-G1
 * ============================================================================
 * 03 §1.4: the bottom drawer is 88px by default, expandable to 200px, and
 * collapses to a 22px rail that keeps the step position visible. WP-G4 owns the
 * real timeline (stepping / rollback / export); G1 only owns the drawer:
 *
 *   - body = `PanelSlotHost slot="bottom"` (empty state names G4),
 *   - rail / footer = a **read-only** step-position bar derived from
 *     `cadStore.steps` + `activeStepIndex` — real data, never a fake percent,
 *   - no play/step buttons yet: they would be non-functional affordances
 *     (G4 registers them through the panel API).
 * ============================================================================
 */
import { AlignJustify, ChevronUp, Maximize2, Minimize2, PanelBottomClose } from "lucide-react";
import {
  IconButton,
  Panel,
  ResizablePanel,
  cn,
} from "../components/primitives";
import { useT } from "../i18n";
import { useCadStore } from "../store/cadStore";
import { useUiStore } from "../store/uiStore";
import { SHELL_METRICS } from "./shellMetrics";
import { PanelSlotHost } from "./PanelHost";
import { useShellText } from "./shellStrings";
import { useStatusDigest } from "./useStatusDigest";

/** How full the step-position rail should be (null when nothing is evaluated). */
function stepProgress(steps: number, activeStepIndex: number): number | null {
  if (steps <= 0) return null;
  const active = Math.min(steps - 1, Math.max(0, Math.trunc(activeStepIndex)));
  return Math.round(((active + 1) / steps) * 100);
}

/** Shared read-only step rail (used by the collapsed rail and the footer). */
function StepRail({ className }: { readonly className?: string }) {
  const text = useShellText();
  const stepCount = useCadStore((state) => state.steps.length);
  const activeStepIndex = useCadStore((state) => state.activeStepIndex);
  const progress = stepProgress(stepCount, activeStepIndex);

  return (
    <div
      data-testid="timeline-track"
      role="progressbar"
      aria-label={text("panel.timelineTrack")}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={progress ?? undefined}
      data-value={progress ?? "unknown"}
      className={cn("relative h-1 min-w-0 flex-1 overflow-hidden rounded-full bg-fill", className)}
    >
      {progress !== null ? (
        <span
          data-testid="timeline-progress"
          className="absolute inset-y-0 left-0 rounded-full bg-accent transition-[width] duration-fast ease-out-apple"
          style={{ width: `${progress}%` }}
        />
      ) : null}
    </div>
  );
}

/**
 * Bottom drawer. `data-testid="timeline-drawer"`; collapsed variant exposes
 * `data-testid="timeline-expand"` so keyboard users can always restore it.
 */
export function TimelineDrawer() {
  const t = useT();
  const text = useShellText();
  const digest = useStatusDigest();

  const collapsed = useUiStore((state) => state.bottomCollapsed);
  const height = useUiStore((state) => state.bottomHeight);
  const setBottomHeight = useUiStore((state) => state.setBottomHeight);
  const toggleTimeline = useUiStore((state) => state.toggleTimeline);

  if (collapsed) {
    return (
      <div
        data-testid="timeline-drawer"
        data-collapsed="true"
        style={{ height: SHELL_METRICS.timelineTrackHeight }}
        className="mat-chrome relative z-chrome flex shrink-0 items-center gap-2 border-t border-separator px-2 text-caption2 text-ink-3"
      >
        <IconButton
          data-testid="timeline-expand"
          icon={ChevronUp}
          size="sm"
          label={text("panel.expandTimeline")}
          aria-expanded={false}
          onClick={() => toggleTimeline()}
        />
        <span className="shrink-0 text-caption text-ink-2">{text("panel.timelineTitle")}</span>
        <span data-testid="timeline-steps" className="shrink-0 tnum">
          {digest.stepsText}
        </span>
        <StepRail />
        <span className="shrink-0 text-caption2 text-ink-4">{text("panel.timelineShort")}</span>
      </div>
    );
  }

  const expandedHeight = Math.max(height, SHELL_METRICS.timelineHeight);
  const canGrow = expandedHeight < SHELL_METRICS.timelineExpandedHeight;

  return (
    <div
      data-testid="timeline-drawer"
      data-collapsed="false"
      className="relative z-chrome flex shrink-0 border-separator"
    >
      <ResizablePanel
        side="bottom"
        size={expandedHeight}
        min={SHELL_METRICS.timelineHeight}
        max={240}
        defaultSize={SHELL_METRICS.timelineHeight}
        onResize={(next) => setBottomHeight(next)}
        onResizeEnd={(next) => setBottomHeight(next)}
        ariaLabel={t("a11y.resizePanelVertical")}
      >
        <Panel
          title={text("panel.timelineTitle")}
          icon={AlignJustify}
          material="chrome"
          padded={false}
          className="h-full"
          bodyClassName="flex min-h-0 flex-1 flex-col"
          footer={
            <div className="flex w-full items-center gap-2">
              <StepRail />
              <span data-testid="timeline-steps" className="shrink-0 tnum">
                {digest.stepsText}
              </span>
            </div>
          }
          actions={
            <>
              <IconButton
                data-testid="timeline-grow"
                icon={canGrow ? Maximize2 : Minimize2}
                size="sm"
                label={
                  canGrow ? text("panel.expandTimeline") : text("panel.collapseTimeline")
                }
                aria-expanded={canGrow}
                onClick={() =>
                  setBottomHeight(
                    canGrow ? SHELL_METRICS.timelineExpandedHeight : SHELL_METRICS.timelineHeight
                  )
                }
              />
              <IconButton
                data-testid="timeline-collapse"
                icon={PanelBottomClose}
                size="sm"
                label={text("panel.collapseTimeline")}
                aria-expanded
                onClick={() => toggleTimeline()}
              />
            </>
          }
        >
          <PanelSlotHost
            slot="bottom"
            emptyTitle={text("panel.timelineEmpty")}
            emptyDescription={text("panel.timelineEmptyDesc")}
            emptyIcon={AlignJustify}
          />
        </Panel>
      </ResizablePanel>
    </div>
  );
}
