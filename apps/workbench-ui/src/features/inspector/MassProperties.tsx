/**
 * AETHER-CAD · MassProperties (WP-G5)
 * ============================================================================
 * Part ④ of the inspector: the honest quality-property block (05 §6.2 H11).
 *
 * Data source: the ACTIVE STEP SNAPSHOT (`steps[activeStepIndex]`), read-only.
 *
 *   volume / surface area / centroid / bbox  ── snapshot base fields (always)
 *   mass / density / inertia / accuracy      ── WP-D1 mass channel (optional)
 *   density_source                           ── AssumedDefault / Assigned
 *   mass_property_note / inertia reason       ── why a field is missing
 *
 * Hard rules:
 *  - `density_source = AssumedDefault` is rendered as a DEGRADED pill with the
 *    literal words "假设默认 7850（未指定材料）" — the UI never presents the
 *    documented default material as if it were the part's actual material,
 *  - `inertia = null` renders the backend's `inertia_unavailable_reason` (or the
 *    snapshot's `mass_property_note`); an all-zero tensor is never substituted,
 *  - missing snapshot ⇒ the whole block is a skeleton with "评估中…",
 *  - no field is ever derived by the UI: if the payload lacks mass, the panel
 *    says so instead of computing volume × density itself.
 */
import { useT } from "../../i18n";
import { useUiText } from "../../lib/uiText";
import {
  AREA_SPEC,
  DENSITY_SPEC,
  INERTIA_UNIT,
  MASS_KG_SPEC,
  formatAxisVector,
  formatBboxSize,
  formatQuantity,
  formatScientific,
  formatSpecValue,
  formatVolumeBoth,
  formatUnavailable,
} from "../../lib/measureFormat";
import {
  SkeletonText,
  Spinner,
  StatusPill,
} from "../../components/primitives";
import { InspectorSection } from "./InspectorSection";
import {
  DENSITY_SOURCE_LABELS,
  MASS_ACCURACY_LABELS,
  resolveLabel,
} from "./labels";
import { hasNoMassChannel, readSnapshotMassFields } from "./snapshotExtras";
import type { ConstructiveStepSnapshot } from "../../types/contracts";

/** Props for {@link MassProperties}. */
export interface MassPropertiesProps {
  readonly snapshot: ConstructiveStepSnapshot | null;
  readonly activeStepIndex: number;
  readonly stepCount: number;
  readonly className?: string;
}

/**
 * Quality block: volume / area / centroid / bbox always; mass / density /
 * inertia only with an explicit provenance, never a fabricated default.
 */
export function MassProperties({
  snapshot,
  activeStepIndex,
  stepCount,
  className,
}: MassPropertiesProps) {
  const text = useUiText();
  const t = useT();
  const title = t("inspect.mass") + text("属性", " properties");

  if (!snapshot) {
    return (
      <InspectorSection title={title} testId="mass-properties-skeleton" className={className}>
        <p role="status" aria-live="polite" className="flex items-center gap-1.5 text-caption text-ink-2">
          <Spinner size={16} label={text("评估中", "Evaluating")} />
          {text("评估中…（等待当前步骤快照）", "Evaluating… (waiting for the active step snapshot)")}
        </p>
        <SkeletonText lines={4} />
        <p className="text-caption2 text-ink-3">
          {text(
            "快照返回前不显示任何体积/质量数字，避免把旧值当成当前值。",
            "No volume/mass numbers are shown before the snapshot arrives, so stale values are never presented as current."
          )}
        </p>
      </InspectorSection>
    );
  }

  const fields = readSnapshotMassFields(snapshot);
  const volume = formatVolumeBoth(snapshot.volume_after_mm3);
  const area = formatQuantity(
    snapshot.surface_area_mm2,
    AREA_SPEC,
    text("内核未返回表面积", "the kernel did not return a surface area")
  );
  const centroid =
    formatAxisVector(snapshot.center_of_mass_mm) ??
    formatUnavailable(text("内核未返回质心", "the kernel did not return a centroid"));
  const bbox =
    formatBboxSize(snapshot.bbox_min_mm, snapshot.bbox_max_mm) ??
    formatUnavailable(text("内核未返回包围盒", "the kernel did not return a bounding box"));

  const massText = formatSpecValue(fields.massKg, MASS_KG_SPEC);
  const densityText = formatSpecValue(fields.densityKgM3, DENSITY_SPEC);

  const missingReason = text(
    "该快照未携带质量属性（WP-D1 质量通道未返回）",
    "this snapshot carries no mass properties (the WP-D1 mass channel was not returned)"
  );
  const massUnavailable = fields.note ?? missingReason;
  const densityUnavailable = fields.note ?? text(
    "该快照未携带密度",
    "this snapshot carries no density"
  );
  const inertiaUnavailable =
    fields.inertiaUnavailableReason ??
    text(
      "该快照未携带惯量张量（null 表示未知，不是零）",
      "this snapshot carries no inertia tensor (null means unknown, not zero)"
    );

  const assumedDefault = fields.densitySource === "AssumedDefault";
  const densitySourceText = resolveLabel(
    DENSITY_SOURCE_LABELS,
    fields.densitySource,
    text,
    "内核未返回密度来源",
    "the kernel did not return a density source"
  );

  const accuracyStatus =
    fields.accuracy === "BrepIntegration"
      ? ("live" as const)
      : fields.accuracy === "AnalyticVolumeOnly"
        ? ("degraded" as const)
        : ("unknown" as const);
  const accuracyText = fields.accuracy
    ? resolveLabel(
        MASS_ACCURACY_LABELS,
        fields.accuracy,
        text,
        "未知精度声明",
        "unknown accuracy statement"
      )
    : text("未提供质量精度声明", "no mass accuracy statement provided");

  return (
    <InspectorSection
      title={title}
      testId="mass-properties"
      className={className}
      hint={text(
        `数据来源：步骤 ${activeStepIndex + 1}/${Math.max(1, stepCount)} · ${
          snapshot.feature_name || "—"
        } 的快照（只读）`,
        `Source: snapshot of step ${activeStepIndex + 1}/${Math.max(1, stepCount)} · ${
          snapshot.feature_name || "—"
        } (read-only)`
      )}
    >
      <dl className="grid grid-cols-[5.5rem_1fr] gap-x-2 gap-y-0.5 text-caption">
        <dt className="text-ink-3">{text("体积", "Volume")}</dt>
        <dd className="min-w-0 break-words font-mono tabular-nums text-ink" data-testid="mass-volume">
          {volume
            ? volume.combined
            : formatUnavailable(text("内核未返回体积", "the kernel did not return a volume"))}
        </dd>

        <dt className="text-ink-3">{text("表面积", "Surface area")}</dt>
        <dd className="font-mono tabular-nums text-ink">{area}</dd>

        <dt className="text-ink-3">{text("质心", "Centroid")}</dt>
        <dd className="min-w-0 font-mono tabular-nums text-ink">{centroid}</dd>

        <dt className="text-ink-3">{text("包围盒", "Bounding box")}</dt>
        <dd className="min-w-0 font-mono tabular-nums text-ink">{bbox}</dd>

        <dt className="text-ink-3">{text("质量", "Mass")}</dt>
        <dd className="min-w-0 break-words font-mono tabular-nums text-ink" data-testid="mass-value">
          {massText ?? formatUnavailable(massUnavailable)}
        </dd>

        <dt className="text-ink-3">{text("密度", "Density")}</dt>
        <dd className="min-w-0 break-words font-mono tabular-nums text-ink" data-testid="density-value">
          {densityText ?? formatUnavailable(densityUnavailable)}
        </dd>

        <dt className="text-ink-3">{text("密度来源", "Density source")}</dt>
        <dd className="min-w-0" data-testid="density-source">
          {fields.densitySource ? (
            <StatusPill
              status={assumedDefault ? "degraded" : "live"}
              text={densitySourceText}
              detail={assumedDefault ? "density_source=AssumedDefault" : "density_source=Assigned"}
            />
          ) : (
            <span className="text-caption text-ink-2">
              {formatUnavailable(
                text("内核未返回密度来源", "the kernel did not return a density source")
              )}
            </span>
          )}
        </dd>
      </dl>

      {assumedDefault && massText ? (
        <p className="rounded-control bg-status-orange/10 px-1.5 py-1 text-caption2 text-status-orange">
          {text(
            "质量由「假设默认 7850 kg/m³」推导，属估算而非材料实测；指定材料后密度来源将变为 Assigned。",
            "Mass is derived from the assumed default 7850 kg/m³; it is an estimate, not a material measurement. Assign a material to change density_source to Assigned."
          )}
        </p>
      ) : null}

      <div className="mt-1 flex min-w-0 flex-col gap-1" data-testid="inertia-block">
        <p className="text-caption text-ink-2">{text("惯量张量（世界原点）", "Inertia tensor (world origin)")}</p>
        {fields.inertiaTensor ? (
          <>
            <table className="w-full border-collapse font-mono text-caption2 tabular-nums text-ink">
              <caption className="sr-only">
                {text(
                  `惯量张量，单位 ${INERTIA_UNIT}`,
                  `Inertia tensor in ${INERTIA_UNIT}`
                )}
              </caption>
              <tbody>
                {fields.inertiaTensor.map((row, rowIndex) => (
                  <tr key={rowIndex}>
                    {row.map((value, columnIndex) => (
                      <td
                        key={columnIndex}
                        className="border-b border-separator/40 px-1 py-0.5 text-right"
                      >
                        {formatScientific(value)}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="text-caption2 text-ink-3">
              {text("单位", "Unit")} {INERTIA_UNIT} ·{" "}
              {text(
                "由后端二阶矩积分得到，UI 未做换算以外的推导",
                "integrated by the backend; the UI performs no derivation beyond display"
              )}
            </p>
          </>
        ) : (
          <p className="min-w-0 break-words rounded-control bg-surface-3 px-1.5 py-1 text-caption2 text-ink-2">
            {text("不可用（原因）", "Unavailable (reason)")}: {inertiaUnavailable}
          </p>
        )}

        <div className="flex flex-wrap items-center gap-1">
          <span className="text-caption2 text-ink-3">{text("质量精度", "Mass accuracy")}</span>
          <StatusPill
            status={accuracyStatus}
            text={accuracyText}
            detail={
              fields.accuracy === "AnalyticVolumeOnly"
                ? text("惯量未知，不是零", "inertia is unknown, not zero")
                : undefined
            }
          />
        </div>
      </div>

      {hasNoMassChannel(fields) ? (
        <p className="text-caption2 text-ink-3">
          {text(
            "该快照没有 WP-D1 质量通道（后端/导出路径未返回密度、质量与惯量）；体积、表面积、质心来自快照基础字段。",
            "This snapshot has no WP-D1 mass channel (the backend/export path returned no density, mass or inertia); volume, surface area and centroid come from the snapshot's base fields."
          )}
        </p>
      ) : null}
    </InspectorSection>
  );
}
