/**
 * AETHER-CAD · Status bar (24px) — WP-G1
 * ============================================================================
 * Eight zones, left → right (03 §6.1), all derived by `useStatusDigest` from
 * real store state — no placeholder numbers:
 *
 *   S1 backend  · LIVE host:port (+ "延迟 —" because no latency is measured)
 *   S2 steps    · "n/N 步", or "步数 —" before any evaluation
 *   S3 unit     · "mm" (the actual display unit; no unit setting exists yet)
 *   S4 coords   · "X — Y — Z —" (cursor coordinates are not wired yet)
 *   S5 selection· "<n>面 —边" (edge selection channel is not wired)
 *   S6 watertight· 水密 / 非水密 / 未知
 *   S7 warnings · healing_warning count, or "—"
 *   S8 message  · last honest message (error / fallback / loading), or "—"
 *
 * Triple encoding for the geometry health zone: icon + text + colour. An
 * unknown is always grey-ish and never green (C12).
 * ============================================================================
 */
import { CircleCheck, CircleDashed, TriangleAlert } from "lucide-react";
import { Icon, StatusPill, cn } from "../components/primitives";
import { useUiStore } from "../store/uiStore";
import { useShellText } from "./shellStrings";
import { useStatusDigest, type WatertightState } from "./useStatusDigest";

const WATERTIGHT_ICON = {
  true: CircleCheck,
  false: TriangleAlert,
  unknown: CircleDashed,
} as const;

const WATERTIGHT_CLASSES: Record<WatertightState, string> = {
  true: "text-status-green",
  false: "text-status-orange",
  unknown: "text-ink-3",
};

/** Props for {@link StatusBar}. */
export interface StatusBarProps {
  /** Optional override for tests / storybook; defaults to the live store hook. */
  readonly compact?: boolean;
}

/**
 * 24px status bar.
 * Each zone exposes a stable `data-testid` and the honesty facts as data
 * attributes so the acceptance sheet can assert "—/未知" instead of 0.
 */
export function StatusBar({ compact = false }: StatusBarProps) {
  const text = useShellText();
  const digest = useStatusDigest();
  const density = useUiStore((state) => state.density);

  return (
    <footer
      data-testid="statusbar"
      role="contentinfo"
      aria-label={text("statusbar.aria")}
      data-density={density}
      data-backend-status={digest.backend.raw}
      data-steps-known={digest.stepsKnown ? "true" : "false"}
      data-watertight={digest.watertight}
      data-warnings-known={digest.warningsKnown ? "true" : "false"}
      style={{ height: 24 }}
      className="mat-chrome relative z-chrome flex shrink-0 items-center gap-2 overflow-hidden border-t border-separator px-2 text-caption2 text-ink-3"
    >
      {/* S1 backend */}
      <span data-testid="status-backend" className="flex min-w-0 shrink-0 items-center gap-1">
        <StatusPill
          status={digest.backend.status}
          text={digest.backend.text}
          detail={digest.backend.detail}
          compact
        />
        {digest.backend.raw === "live" ? (
          <span
            data-testid="status-latency"
            title={`${text("status.latency")} —`}
            className="tnum text-ink-3"
          >
            {digest.backend.latencyText}
          </span>
        ) : null}
      </span>

      <ZoneDivider />

      {/* S2 steps */}
      <span data-testid="status-steps" className="shrink-0 tnum" title={text("status.stepsLabel")}>
        {digest.stepsText}
      </span>

      <ZoneDivider />

      {/* S3 unit */}
      <span data-testid="status-unit" className="shrink-0" title={text("status.unitLabel")}>
        {digest.unitText}
      </span>

      <ZoneDivider />

      {/* S4 coordinates (no source yet ⇒ explicit dashes) */}
      <span
        data-testid="status-coordinates"
        data-known={digest.coordinatesKnown ? "true" : "false"}
        className="shrink-0 tnum"
        title={text("status.coordinatesLabel")}
      >
        {digest.coordinatesText}
      </span>

      <ZoneDivider />

      {/* S5 selection */}
      <span
        data-testid="status-selection"
        data-edges-known={digest.edgesCount === null ? "false" : "true"}
        className="shrink-0 tnum"
        title={digest.selectionTitle}
      >
        {digest.selectionText}
      </span>

      <ZoneDivider />

      {/* S6 geometry health (triple encoded) */}
      <span
        data-testid="status-watertight"
        data-state={digest.watertight}
        title={text("status.watertightLabel")}
        className={cn(
          "flex shrink-0 items-center gap-1",
          WATERTIGHT_CLASSES[digest.watertight]
        )}
      >
        <Icon icon={WATERTIGHT_ICON[digest.watertight]} size={16} />
        <span className={digest.watertight === "unknown" ? "text-ink-3" : undefined}>
          {digest.watertightText}
        </span>
      </span>

      <ZoneDivider />

      {/* S7 degraded/warning count */}
      <span
        data-testid="status-warnings"
        data-known={digest.warningsKnown ? "true" : "false"}
        className={cn(
          "shrink-0 tnum",
          digest.warningsCount !== null && digest.warningsCount > 0
            ? "text-status-orange"
            : "text-ink-3"
        )}
        title={text("status.warningsLabel")}
      >
        {`${text("status.warningsLabel")} ${digest.warningsText}`}
      </span>

      <ZoneDivider />

      {/* S8 latest message */}
      <span
        data-testid="status-message"
        data-kind={digest.messageIsError ? "error" : digest.hasMessage ? "info" : "none"}
        title={digest.messageText}
        className={cn(
          "min-w-0 flex-1 truncate-line",
          digest.messageIsError ? "text-status-red" : "text-ink-3"
        )}
      >
        {!compact ? `${text("status.messageLabel")} · ` : null}
        {digest.messageText}
      </span>
    </footer>
  );
}

/** Hairline separator between status zones (decorative). */
function ZoneDivider() {
  return <span aria-hidden="true" className="h-3 w-px shrink-0 bg-separator" />;
}
