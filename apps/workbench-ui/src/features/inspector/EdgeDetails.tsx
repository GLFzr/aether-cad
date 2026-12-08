/**
 * AETHER-CAD · EdgeDetails (WP-G5)
 * ============================================================================
 * Part ② for edge selections, driven by `EdgeMetadataContract`
 * (`types/contracts.ts:54`): length, midpoint, tangent, dihedral angle,
 * convexity and adjacent faces. Same honesty rules as `FaceDetails`:
 * missing / zero-direction values render `不可用（原因）`, never 0.
 *
 * NOTE (integration): `EdgeMetadataContract` carries NO `provenance_feature`
 * (only faces do), so the edge panel does not claim a feature provenance. The
 * inspector explains that explicitly instead of guessing from adjacency.
 */
import { useUiText } from "../../lib/uiText";
import {
  ANGLE_SPEC,
  DIRECTION_SPEC,
  LENGTH_SPEC,
  formatAxisVector,
  formatQuantity,
  formatUnavailable,
  hasUsableDirection,
} from "../../lib/measureFormat";
import { Badge, cn } from "../../components/primitives";
import { useInspectorSelectionStore } from "./store/selectionStore";
import { CONVEXITY_LABELS, resolveLabel } from "./labels";
import { convexityKey } from "./selectors";
import type { EdgeMetadataContract } from "../../types/contracts";

/** Props for {@link EdgeDetails}. */
export interface EdgeDetailsProps {
  readonly edges: readonly EdgeMetadataContract[];
  readonly missingEdgeIds: readonly number[];
  readonly selectedEdgeIds: readonly number[];
  /** Highlight seam override (defaults to the local inspector edge store). */
  readonly onToggleEdge?: (edgeId: number) => void;
  readonly className?: string;
}

/** Full metadata grid of one edge. */
export function EdgePropertyGrid({ edge }: { readonly edge: EdgeMetadataContract }) {
  const text = useUiText();
  const convexity = resolveLabel(
    CONVEXITY_LABELS,
    edge.convexity,
    text,
    "未知凸性",
    "Unknown convexity"
  );
  const length = formatQuantity(
    edge.length_mm,
    LENGTH_SPEC,
    text("内核未返回边长", "the kernel did not return the edge length")
  );
  const midpoint = formatAxisVector(edge.midpoint_mm);
  const tangent = hasUsableDirection(edge.tangent)
    ? formatAxisVector(edge.tangent, DIRECTION_SPEC)
    : null;
  const dihedral = formatQuantity(
    edge.dihedral_angle_deg,
    ANGLE_SPEC,
    text("内核未返回二面角", "the kernel did not return the dihedral angle")
  );
  const adjacent =
    edge.adjacent_face_ids.length > 0
      ? edge.adjacent_face_ids.map((id) => `F${id}`).join(" · ")
      : formatUnavailable(text("内核未返回相邻面", "the kernel did not return adjacent faces"));

  return (
    <div className="min-w-0" data-testid="edge-details">
      <p className="min-w-0 truncate-line text-body-em text-ink">
        {text(`边 E${edge.edge_id}`, `Edge E${edge.edge_id}`)}{" "}
        <span className="text-ink-3">· {convexity}</span>
      </p>
      <dl className="mt-1 grid grid-cols-[5.5rem_1fr] gap-x-2 gap-y-0.5 text-caption">
        <dt className="text-ink-3">{text("长度", "Length")}</dt>
        <dd className="font-mono tabular-nums text-ink">{length}</dd>

        <dt className="text-ink-3">{text("中点", "Midpoint")}</dt>
        <dd className="min-w-0 font-mono tabular-nums text-ink">
          {midpoint ?? formatUnavailable(text("内核未返回中点", "the kernel did not return a midpoint"))}
        </dd>

        <dt className="text-ink-3">{text("切向", "Tangent")}</dt>
        <dd className="min-w-0 font-mono tabular-nums text-ink">
          {tangent ??
            formatUnavailable(
              text("内核未返回有效切向（零向量）", "the kernel returned no valid tangent (zero vector)")
            )}
        </dd>

        <dt className="text-ink-3">{text("二面角", "Dihedral angle")}</dt>
        <dd className="font-mono tabular-nums text-ink">{dihedral}</dd>

        <dt className="text-ink-3">{text("凸性", "Convexity")}</dt>
        <dd className="min-w-0 truncate-line text-ink">
          {convexity}
          <span className="ml-1 font-mono text-caption2 text-ink-4">{edge.convexity}</span>
        </dd>

        <dt className="text-ink-3">{text("相邻面", "Adjacent faces")}</dt>
        <dd className="min-w-0 break-words font-mono text-caption2 text-ink-2">{adjacent}</dd>
      </dl>
    </div>
  );
}

/** Edge part of the geometry section. */
export function EdgeDetails({
  edges,
  missingEdgeIds,
  selectedEdgeIds,
  onToggleEdge,
  className,
}: EdgeDetailsProps) {
  const text = useUiText();
  const storeToggle = useInspectorSelectionStore((state) => state.toggleSelectedEdge);
  const toggle = onToggleEdge ?? storeToggle;

  if (edges.length === 0 && missingEdgeIds.length === 0) {
    return null;
  }

  return (
    <div data-testid="edge-details-section" className={cn("flex min-w-0 flex-col gap-1.5", className)}>
      {edges.length === 1 ? <EdgePropertyGrid edge={edges[0]!} /> : null}

      {edges.length > 1 ? (
        <div className="flex min-w-0 flex-col gap-0.5">
          <p className="text-caption2 text-ink-3">
            {text(
              "点击行可高亮该边（本地边选择通道，待 G3 视口选择正式接线）",
              "Click a row to highlight the edge (local edge-selection channel; G3 viewport picking will own it)"
            )}
          </p>
          {edges.map((edge) => {
            const selected = selectedEdgeIds.includes(edge.edge_id);
            const convexity = resolveLabel(
              CONVEXITY_LABELS,
              edge.convexity,
              text,
              "未知凸性",
              "Unknown convexity"
            );
            const length = formatQuantity(
              edge.length_mm,
              LENGTH_SPEC,
              text("长度不可用", "length unavailable")
            );
            return (
              <button
                key={edge.edge_id}
                type="button"
                data-testid={`edge-row-${edge.edge_id}`}
                aria-pressed={selected}
                aria-label={text(
                  `边 E${edge.edge_id}，${convexity}，长度 ${length}，点击高亮`,
                  `Edge E${edge.edge_id}, ${convexity}, length ${length}; click to highlight`
                )}
                onClick={() => toggle(edge.edge_id)}
                className="flex min-h-row min-w-0 items-center gap-1.5 rounded-control px-1.5 text-left hover:bg-fill-hover focus-visible:outline-2 focus-visible:outline-offset-1"
              >
                <span className="shrink-0 font-mono text-caption text-ink">E{edge.edge_id}</span>
                <Badge variant="neutral" className="shrink-0">
                  {resolveLabel(
                    CONVEXITY_LABELS,
                    convexityKey(edge.convexity),
                    text,
                    "未知凸性",
                    "Unknown convexity"
                  )}
                </Badge>
                <span className="min-w-0 flex-1 truncate-line font-mono text-caption tabular-nums text-ink-2">
                  {length}
                </span>
                <span className="shrink-0 font-mono text-caption2 text-ink-3">
                  {text(
                    `${edge.adjacent_face_ids.length} 个相邻面`,
                    `${edge.adjacent_face_ids.length} adjacent faces`
                  )}
                </span>
              </button>
            );
          })}
        </div>
      ) : null}

      {missingEdgeIds.length > 0 ? (
        <div className="flex flex-col gap-0.5" data-testid="edge-missing-rows">
          {missingEdgeIds.map((edgeId) => (
            <p key={edgeId} className="text-caption2 text-status-orange">
              {text(
                `边 E${edgeId}：不可用（当前步骤快照中没有该边的元数据，模型可能已重建）`,
                `Edge E${edgeId}: unavailable (no metadata for it in the active step snapshot; the model may have been rebuilt)`
              )}
            </p>
          ))}
        </div>
      ) : null}
    </div>
  );
}
