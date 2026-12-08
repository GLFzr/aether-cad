/**
 * AETHER-CAD · FaceDetails (WP-G5)
 * ============================================================================
 * Part ② for face selections. Single selection shows the full metadata grid;
 * multi-selection shows compact, clickable rows (one per face) plus the
 * aggregate summary in `SelectionSummary`.
 *
 * Every field is read from `FaceMetadataContract` (`types/contracts.ts:41`) and
 * rendered through the shared `NumberFormatSpec` specs. Rules:
 *  - an absent / non-finite / semantically-undefined value renders
 *    `不可用（原因）`, never 0 (05 §6.2 H11 / plan C12),
 *  - a zero-length normal is NOT a direction: curved faces have no single one,
 *    so the cell explains that instead of printing 0.000,
 *  - `cylinder_radius_mm` is only shown when the contract has it; a cylinder
 *    without a radius says the metadata is missing instead of hiding it,
 *  - clicking a row calls the highlight seam (`toggleSelectedFaceId` by
 *    default; the viewport picker remains the owner of selection semantics).
 */
import { useUiText } from "../../lib/uiText";
import {
  AREA_SPEC,
  DIRECTION_SPEC,
  LENGTH_SPEC,
  formatAxisVector,
  formatBboxCorners,
  formatBboxSize,
  formatQuantity,
  formatUnavailable,
  hasUsableDirection,
} from "../../lib/measureFormat";
import { useCadStore } from "../../store/cadStore";
import { useT } from "../../i18n";
import { Badge, cn } from "../../components/primitives";import { SURFACE_KIND_LABELS, resolveLabel } from "./labels";
import { surfaceKindKey } from "./selectors";
import type { FaceMetadataContract } from "../../types/contracts";

/** Props for {@link FaceDetails}. */
export interface FaceDetailsProps {
  readonly faces: readonly FaceMetadataContract[];
  readonly missingFaceIds: readonly number[];
  readonly selectedFaceIds: readonly number[];
  /** Highlight seam override (tests / future viewport store). */
  readonly onToggleFace?: (faceId: number) => void;
  readonly className?: string;
}

/** Full metadata grid of one face. */
export function FacePropertyGrid({ face }: { readonly face: FaceMetadataContract }) {
  const text = useUiText();
  const t = useT();
  const kind = surfaceKindKey(face.surface_kind);
  const kindLabel = resolveLabel(
    SURFACE_KIND_LABELS,
    face.surface_kind,
    text,
    "未知表面类型",
    "Unknown surface type"
  );

  const area = formatQuantity(
    face.area_mm2,
    AREA_SPEC,
    text("内核未返回该面面积", "the kernel did not return this face's area")
  );
  const centroid = formatAxisVector(face.centroid_mm);
  const normalText = hasUsableDirection(face.normal)
    ? formatAxisVector(face.normal, DIRECTION_SPEC)
    : null;
  const normalReason =
    kind === "Plane"
      ? text("内核未返回有效法向（零向量）", "the kernel returned no valid normal (zero vector)")
      : text(
          "该曲面没有单一法向（内核返回零向量）",
          "this surface has no single normal (kernel returned a zero vector)"
        );
  const bboxSize = formatBboxSize(face.bbox_min_mm, face.bbox_max_mm);
  const bboxCorners = formatBboxCorners(face.bbox_min_mm, face.bbox_max_mm);
  const provenance = face.provenance_feature
    ? face.provenance_feature
    : formatUnavailable(text("内核未返回来源特征", "the kernel did not return a provenance feature"));
  const radiusAvailable =
    typeof face.cylinder_radius_mm === "number" && Number.isFinite(face.cylinder_radius_mm);
  const showRadiusRow = kind === "Cylinder" || face.cylinder_radius_mm != null;

  return (
    <div className="min-w-0" data-testid="face-details">
      <p className="min-w-0 truncate-line text-body-em text-ink" title={kindLabel}>
        {text(`面 F${face.face_id}`, `Face F${face.face_id}`)}{" "}
        <span className="text-ink-3">· {kindLabel}</span>
      </p>
      <dl className="mt-1 grid grid-cols-[5.5rem_1fr] gap-x-2 gap-y-0.5 text-caption">
        <dt className="text-ink-3">{text("表面类型", "Surface kind")}</dt>
        <dd className="min-w-0 truncate-line text-ink">
          {kindLabel}
          <span className="ml-1 font-mono text-caption2 text-ink-4">{face.surface_kind}</span>
        </dd>

        <dt className="text-ink-3">{text("面积", "Area")}</dt>
        <dd className="font-mono tabular-nums text-ink">{area}</dd>

        <dt className="text-ink-3">{text("质心", "Centroid")}</dt>
        <dd className="min-w-0 font-mono tabular-nums text-ink">
          {centroid ?? formatUnavailable(text("内核未返回质心", "the kernel did not return a centroid"))}
        </dd>

        <dt className="text-ink-3">{text("法向", "Normal")}</dt>
        <dd className="min-w-0 font-mono tabular-nums text-ink">
          {normalText ?? formatUnavailable(normalReason)}
        </dd>

        <dt className="text-ink-3">{text("包围盒尺寸", "BBox size")}</dt>
        <dd className="min-w-0 font-mono tabular-nums text-ink">
          {bboxSize ?? formatUnavailable(text("内核未返回包围盒", "the kernel did not return a bounding box"))}
        </dd>

        <dt className="text-ink-3">{text("包围盒范围", "BBox range")}</dt>
        <dd className="min-w-0 break-words font-mono tabular-nums text-caption2 text-ink-2">
          {bboxCorners ?? formatUnavailable(text("内核未返回包围盒", "the kernel did not return a bounding box"))}
        </dd>

        <dt className="text-ink-3">{text("来源特征", "Provenance")}</dt>
        <dd className="min-w-0 truncate-line font-mono text-ink">{provenance}</dd>

        <dt className="text-ink-3">{text("内腔", "Inner cavity")}</dt>
        <dd className="text-ink">
          {face.is_inner_cavity ? t("common.yes") : t("common.no")}
        </dd>

        {showRadiusRow ? (
          <>
            <dt className="text-ink-3">{text("圆柱半径", "Cylinder radius")}</dt>
            <dd className="font-mono tabular-nums text-ink">
              {radiusAvailable
                ? formatQuantity(
                    face.cylinder_radius_mm,
                    LENGTH_SPEC,
                    text("内核未返回半径", "the kernel did not return a radius")
                  )
                : formatUnavailable(
                    text("内核未返回圆柱半径", "the kernel did not return the cylinder radius")
                  )}
            </dd>
          </>
        ) : null}
      </dl>
    </div>
  );
}

/** Face part of the geometry section. */
export function FaceDetails({
  faces,
  missingFaceIds,
  selectedFaceIds,
  onToggleFace,
  className,
}: FaceDetailsProps) {
  const text = useUiText();
  const storeToggle = useCadStore((state) => state.toggleSelectedFaceId);
  const toggle = onToggleFace ?? storeToggle;

  if (faces.length === 0 && missingFaceIds.length === 0) {
    return null;
  }

  return (
    <div data-testid="face-details-section" className={cn("flex min-w-0 flex-col gap-1.5", className)}>
      {faces.length === 1 ? <FacePropertyGrid face={faces[0]!} /> : null}

      {faces.length > 1 ? (
        <div className="flex min-w-0 flex-col gap-0.5">
          <p className="text-caption2 text-ink-3">
            {text(
              "点击行可在视口中高亮该面（调用 toggleSelectedFaceId）",
              "Click a row to highlight the face in the viewport (calls toggleSelectedFaceId)"
            )}
          </p>
          {faces.map((face) => {
            const selected = selectedFaceIds.includes(face.face_id);
            const kindLabel = resolveLabel(
              SURFACE_KIND_LABELS,
              face.surface_kind,
              text,
              "未知表面类型",
              "Unknown surface type"
            );
            const areaText = formatQuantity(
              face.area_mm2,
              AREA_SPEC,
              text("面积不可用", "area unavailable")
            );
            return (
              <button
                key={face.face_id}
                type="button"
                data-testid={`face-row-${face.face_id}`}
                aria-pressed={selected}
                aria-label={text(
                  `面 F${face.face_id}，${kindLabel}，面积 ${areaText}，点击高亮`,
                  `Face F${face.face_id}, ${kindLabel}, area ${areaText}; click to highlight`
                )}
                onClick={() => toggle(face.face_id)}
                className="flex min-h-row min-w-0 items-center gap-1.5 rounded-control px-1.5 text-left hover:bg-fill-hover focus-visible:outline-2 focus-visible:outline-offset-1"
              >
                <span className="shrink-0 font-mono text-caption text-ink">F{face.face_id}</span>
                <Badge variant="neutral" className="shrink-0">
                  {kindLabel}
                </Badge>
                <span className="min-w-0 flex-1 truncate-line font-mono text-caption tabular-nums text-ink-2">
                  {areaText}
                </span>
                <span className="min-w-0 max-w-[45%] truncate-line font-mono text-caption2 text-ink-3">
                  {face.provenance_feature || "—"}
                </span>
              </button>
            );
          })}
        </div>
      ) : null}

      {missingFaceIds.length > 0 ? (
        <div className="flex flex-col gap-0.5" data-testid="face-missing-rows">
          {missingFaceIds.map((faceId) => (
            <p key={faceId} className="text-caption2 text-status-orange">
              {text(
                `面 F${faceId}：不可用（当前步骤快照中没有该面的元数据，模型可能已重建）`,
                `Face F${faceId}: unavailable (no metadata for it in the active step snapshot; the model may have been rebuilt)`
              )}
            </p>
          ))}
        </div>
      ) : null}
    </div>
  );
}
