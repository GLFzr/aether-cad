/**
 * AETHER-CAD · SelectionSummary (WP-G5)
 * ============================================================================
 * Part ① of the three-part inspector: "what is selected?" (03 §5.1).
 *
 *  - single object: `面 F12 · 圆柱面`
 *  - multi object:  counts + aggregates (total area / total length / kind
 *    distribution / provenance), because showing one object's numbers for a
 *    multi-selection would be a lie about the other objects,
 *  - selected ids the snapshot no longer knows are counted and called out
 *    ("重建后失效"), never dropped silently,
 *  - when an aggregate cannot be computed (non-finite backend value) the value
 *    is reported as unavailable, not summed as if it were 0.
 */
import { useUiText } from "../../lib/uiText";
import { AREA_SPEC, LENGTH_SPEC, formatSpecValue } from "../../lib/measureFormat";
import { Badge } from "../../components/primitives";
import {
  CONVEXITY_LABELS,
  SURFACE_KIND_LABELS,
  resolveLabel,
} from "./labels";
import type { EdgeAggregate, FaceAggregate } from "./selectors";
import type { EdgeMetadataContract, FaceMetadataContract } from "../../types/contracts";

/** Props for {@link SelectionSummary}. */
export interface SelectionSummaryProps {
  readonly faces: readonly FaceMetadataContract[];
  readonly edges: readonly EdgeMetadataContract[];
  readonly faceAggregate: FaceAggregate;
  readonly edgeAggregate: EdgeAggregate;
  readonly missingFaceIds: readonly number[];
  readonly missingEdgeIds: readonly number[];
}

/** Selection target card: counts, aggregates and kind distribution. */
export function SelectionSummary({
  faces,
  edges,
  faceAggregate,
  edgeAggregate,
  missingFaceIds,
  missingEdgeIds,
}: SelectionSummaryProps) {
  const text = useUiText();
  const total = faces.length + edges.length;
  const singleFace = faces.length === 1 && edges.length === 0;
  const singleEdge = edges.length === 1 && faces.length === 0;
  const missingTotal = missingFaceIds.length + missingEdgeIds.length;

  const headline = singleFace
    ? text(
        `面 F${faces[0]!.face_id} · ${resolveLabel(
          SURFACE_KIND_LABELS,
          faces[0]!.surface_kind,
          text,
          "未知表面类型",
          "Unknown surface type"
        )}`,
        `Face F${faces[0]!.face_id} · ${resolveLabel(
          SURFACE_KIND_LABELS,
          faces[0]!.surface_kind,
          text,
          "Unknown surface type",
          "Unknown surface type"
        )}`
      )
    : singleEdge
      ? text(
          `边 E${edges[0]!.edge_id} · ${resolveLabel(
            CONVEXITY_LABELS,
            edges[0]!.convexity,
            text,
            "未知凸性",
            "Unknown convexity"
          )}`,
          `Edge E${edges[0]!.edge_id} · ${resolveLabel(
            CONVEXITY_LABELS,
            edges[0]!.convexity,
            text,
            "Unknown convexity",
            "Unknown convexity"
          )}`
        )
      : total === 0
        ? text("已选对象在当前快照中不可用", "Selected objects are unavailable in the active snapshot")
        : text(
            `${[
              faces.length > 0 ? `${faces.length} 个面` : null,
              edges.length > 0 ? `${edges.length} 条边` : null,
            ]
              .filter(Boolean)
              .join(" · ")}`,
            `${[
              faces.length > 0 ? `${faces.length} face(s)` : null,
              edges.length > 0 ? `${edges.length} edge(s)` : null,
            ]
              .filter(Boolean)
              .join(" · ")}`
          );

  const totalAreaText = faceAggregate.hasUnknownArea
    ? text("不可用（部分面面积缺失）", "Unavailable (some face areas are missing)")
    : (formatSpecValue(faceAggregate.totalAreaMm2, AREA_SPEC) ??
      text("不可用（内核未返回面积）", "Unavailable (no area from the kernel)"));
  const totalLengthText = edgeAggregate.hasUnknownLength
    ? text("不可用（部分边长缺失）", "Unavailable (some edge lengths are missing)")
    : (formatSpecValue(edgeAggregate.totalLengthMm, LENGTH_SPEC) ??
      text("不可用（内核未返回边长）", "Unavailable (no edge length from the kernel)"));

  return (
    <div data-testid="selection-summary" className="flex min-w-0 flex-col gap-1.5">
      <p className="min-w-0 truncate-line text-body-em text-ink" title={headline}>
        {headline}
      </p>

      {total === 0 ? (
        <p className="text-caption text-ink-3">
          {text("尚未选择对象。", "Nothing is selected yet.")}
        </p>
      ) : (
        <dl className="grid grid-cols-[auto_1fr] gap-x-2 gap-y-0.5 text-caption">
          {faces.length > 0 ? (
            <>
              <dt className="text-ink-3">{text("总面积", "Total area")}</dt>
              <dd className="font-mono tabular-nums text-ink">{totalAreaText}</dd>
            </>
          ) : null}
          {edges.length > 0 ? (
            <>
              <dt className="text-ink-3">{text("总长度", "Total length")}</dt>
              <dd className="font-mono tabular-nums text-ink">{totalLengthText}</dd>
            </>
          ) : null}
          {faceAggregate.provenanceFeatures.length > 0 ? (
            <>
              <dt className="text-ink-3">{text("来源", "Provenance")}</dt>
              <dd className="min-w-0 truncate-line text-ink">
                {faceAggregate.provenanceFeatures.length === 1
                  ? faceAggregate.provenanceFeatures[0]
                  : text(
                      `${faceAggregate.provenanceFeatures[0]} 等 ${faceAggregate.provenanceFeatures.length} 个特征`,
                      `${faceAggregate.provenanceFeatures[0]} and ${
                        faceAggregate.provenanceFeatures.length - 1
                      } more`
                    )}
              </dd>
            </>
          ) : null}
        </dl>
      )}

      {faceAggregate.bySurfaceKind.length > 0 ? (
        <div className="flex flex-wrap items-center gap-1">
          <span className="text-caption2 text-ink-3">{text("类型分布", "Kind mix")}</span>
          {faceAggregate.bySurfaceKind.map((entry) => (
            <Badge
              key={entry.kind}
              variant="neutral"
              title={text(`表面类型 ${entry.kind}`, `Surface kind ${entry.kind}`)}
            >
              {resolveLabel(
                SURFACE_KIND_LABELS,
                entry.kind,
                text,
                "未知表面类型",
                "Unknown surface type"
              )}{" "}
              ×{entry.count}
            </Badge>
          ))}
        </div>
      ) : null}

      {edgeAggregate.byConvexity.length > 0 ? (
        <div className="flex flex-wrap items-center gap-1">
          <span className="text-caption2 text-ink-3">{text("凸性分布", "Convexity mix")}</span>
          {edgeAggregate.byConvexity.map((entry) => (
            <Badge
              key={entry.kind}
              variant="neutral"
              title={text(`凸性 ${entry.kind}`, `Convexity ${entry.kind}`)}
            >
              {resolveLabel(CONVEXITY_LABELS, entry.kind, text, "未知凸性", "Unknown convexity")} ×
              {entry.count}
            </Badge>
          ))}
        </div>
      ) : null}

      {missingTotal > 0 ? (
        <p
          data-testid="selection-missing"
          className="rounded-control bg-status-orange/10 px-1.5 py-1 text-caption2 text-status-orange"
        >
          {text(
            `${missingTotal} 个已选对象在当前步骤快照中没有元数据（可能已重建，建议重新拾取）。`,
            `${missingTotal} selected object(s) have no metadata in the active step snapshot (probably rebuilt; re-pick them).`
          )}
        </p>
      ) : null}
    </div>
  );
}
