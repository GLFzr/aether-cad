/**
 * AETHER-CAD · FeatureProvenance (WP-G5)
 * ============================================================================
 * Part ③ of the three-part inspector: "where did this geometry come from?"
 * (03 §5.1). A face carries `provenance_feature`; this block resolves that name
 * against the constructive timeline and shows the step that produced it:
 *
 *   op kind, source lines, volume delta, execution time, watertightness and —
 *   when the kernel degraded the feature — the structured `healing_warning`
 *   (requested → fallback + reason) as a DEGRADED pill (05 §6.2 H13).
 *
 * A provenance name with no matching step is reported as unavailable instead of
 * guessing which feature it belonged to.
 */
import { useT } from "../../i18n";
import { useUiText } from "../../lib/uiText";
import {
  Badge,
  StatusPill,
  cn,
} from "../../components/primitives";
import { formatNumber } from "../../components/primitives";
import { formatVolumeDelta } from "../../lib/format";
import { LENGTH_SPEC, formatSpecValue } from "../../lib/measureFormat";
import { OP_KIND_LABELS, resolveLabel } from "./labels";
import type { ProvenanceEntry } from "./selectors";

/** Props for {@link FeatureProvenance}. */
export interface FeatureProvenanceProps {
  readonly entries: readonly ProvenanceEntry[];
  /** Maximum entries rendered before a "more" note (defaults to 6). */
  readonly limit?: number;
  readonly className?: string;
}

/** Resolve one provenance feature against the constructive timeline. */
export function FeatureProvenance({ entries, limit = 6, className }: FeatureProvenanceProps) {
  const text = useUiText();
  const t = useT();

  if (entries.length === 0) {
    return (
      <p className={cn("text-caption2 text-ink-3", className)}>
        {text(
          "无可用的来源特征（未选中带 provenance_feature 的面）。",
          "No provenance available (no selected face carries provenance_feature)."
        )}
      </p>
    );
  }

  const shown = entries.slice(0, limit);
  const remaining = entries.length - shown.length;

  return (
    <div className={cn("flex min-w-0 flex-col gap-1", className)} data-testid="feature-provenance">
      {shown.map((entry) => {
        const step = entry.steps.length > 0 ? entry.steps[entry.steps.length - 1]! : null;
        if (!step) {
          return (
            <div
              key={entry.featureName}
              data-testid={`provenance-${entry.featureName}`}
              className="min-w-0 rounded-control bg-surface-2/50 px-1.5 py-1 ring-1 ring-inset ring-separator/60"
            >
              <p className="min-w-0 truncate-line font-mono text-caption text-ink">
                {entry.featureName}
              </p>
              <p className="text-caption2 text-status-orange">
                {text(
                  "不可用（当前时间线中没有与该来源同名的特征步）",
                  "Unavailable (no step in the active timeline has this feature name)"
                )}
              </p>
            </div>
          );
        }

        const opLabel = resolveLabel(
          OP_KIND_LABELS,
          step.op_kind,
          text,
          "未知操作",
          "Unknown operation"
        );
        const linesAvailable = step.source_span.start_line > 0 || step.source_span.end_line > 0;
        const linesText = linesAvailable
          ? `L${step.source_span.start_line}–${step.source_span.end_line}`
          : text("不可用（快照未提供源码行）", "unavailable (the snapshot has no source line)");
        const deltaText = Number.isFinite(step.volume_delta_mm3)
          ? formatVolumeDelta(step.volume_delta_mm3, 2)
          : text("不可用（内核未返回体积增量）", "unavailable (no volume delta from the kernel)");
        const timeText = formatSpecValue(step.execution_time_ms, {
          precision: 1,
          unit: "ms",
          spaceBeforeUnit: true,
        });
        const healing = step.healing_warning ?? null;

        return (
          <div
            key={entry.featureName}
            data-testid={`provenance-${entry.featureName}`}
            className="min-w-0 rounded-control bg-surface-2/50 px-1.5 py-1 ring-1 ring-inset ring-separator/60"
          >
            <div className="flex min-w-0 items-center gap-1">
              <p className="min-w-0 flex-1 truncate-line font-mono text-caption text-ink">
                {entry.featureName}
              </p>
              <Badge variant="neutral" title={text(`操作类型 ${step.op_kind}`, `Operation ${step.op_kind}`)}>
                {opLabel}
              </Badge>
            </div>
            <dl className="mt-0.5 grid grid-cols-[4.5rem_1fr] gap-x-2 gap-y-0.5 text-caption2">
              <dt className="text-ink-3">{text("源码行", "Source lines")}</dt>
              <dd className="font-mono text-ink-2">{linesText}</dd>
              <dt className="text-ink-3">{text("体积增量", "Volume delta")}</dt>
              <dd className="font-mono tabular-nums text-ink-2">{deltaText}</dd>
              <dt className="text-ink-3">{text("耗时", "Time")}</dt>
              <dd className="font-mono tabular-nums text-ink-2">
                {timeText ?? text("不可用（未计时）", "unavailable (not timed)")}
              </dd>
              <dt className="text-ink-3">{text("水密", "Watertight")}</dt>
              <dd>
                {step.is_watertight ? (
                  <Badge variant="success" title={t("status.watertight")}>
                    {t("status.watertight")}
                  </Badge>
                ) : (
                  <Badge variant="warning" title={t("status.notWatertight")}>
                    {t("status.notWatertight")}
                  </Badge>
                )}
              </dd>
            </dl>

            {healing ? (
              <div className="mt-1">
                <StatusPill
                  status="degraded"
                  text={text(
                    `已降级：${formatNumber(healing.requested_value_mm, LENGTH_SPEC)} → ${formatNumber(
                      healing.fallback_value_mm,
                      LENGTH_SPEC
                    )}`,
                    `Degraded: ${formatNumber(
                      healing.requested_value_mm,
                      LENGTH_SPEC
                    )} → ${formatNumber(healing.fallback_value_mm, LENGTH_SPEC)}`
                  )}
                  detail={healing.reason}
                />
              </div>
            ) : null}

            {entry.steps.length > 1 ? (
              <p className="mt-0.5 text-caption2 text-ink-3">
                {text(
                  `该特征对应 ${entry.steps.length} 个快照步（显示最后一步）`,
                  `${entry.steps.length} snapshot steps belong to this feature (showing the last)`
                )}
              </p>
            ) : null}
          </div>
        );
      })}

      {remaining > 0 ? (
        <p className="text-caption2 text-ink-3">
          {text(
            `另有 ${remaining} 个来源特征未列出`,
            `${remaining} more provenance feature(s) not listed`
          )}
        </p>
      ) : null}
    </div>
  );
}
