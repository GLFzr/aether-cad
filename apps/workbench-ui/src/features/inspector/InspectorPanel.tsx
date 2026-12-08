/**
 * AETHER-CAD · InspectorPanel (WP-G5)
 * ============================================================================
 * The right-dock property inspector. Three-part reading order (03 §5.1):
 *
 *   ① 选择摘要      SelectionSummary — what is selected (counts + aggregates)
 *   ② 几何属性      FaceDetails / EdgeDetails — metadata of the selection
 *   ③ 特征 / 来源   FeatureProvenance — which constructive step produced it
 *   ── 质量属性     MassProperties — step-level quality block (always visible)
 *
 * Data flow: read-only fine-grained selectors over `cadStore`
 * (`steps` / `activeStepIndex` / `selectedFaceIds` / `toggleSelectedFaceId`);
 * edge selection comes from the temporary local store (see
 * `store/selectionStore.ts`). The panel never writes model state — the only
 * write is the selection-highlight seam explicitly allowed by the task
 * (`toggleSelectedFaceId`).
 *
 * Integration: pass `<ParamsPanel/>` as `paramsSlot` to get the IA's
 * "面 / 参数" tab pair in one dock; omit it for a standalone inspector. Set
 * `embedded` when the shell already provides the panel chrome.
 */
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { PanelRight } from "lucide-react";
import { useCadStore } from "../../store/cadStore";
import { useT } from "../../i18n";
import { useUiText } from "../../lib/uiText";
import {
  Badge,
  EmptyState,
  Panel,
  Tabs,
  TabPanel,
  cn,
} from "../../components/primitives";
import { useInspectorSelectionStore } from "./store/selectionStore";
import { useInspectorTabStore } from "./store/tabStore";
import {
  aggregateEdges,
  aggregateFaces,
  selectActiveSnapshot,
  selectProvenanceEntries,
  selectSelectedEdges,
  selectSelectedFaces,
} from "./selectors";
import { InspectorSection } from "./InspectorSection";
import { SelectionSummary } from "./SelectionSummary";
import { FaceDetails } from "./FaceDetails";
import { EdgeDetails } from "./EdgeDetails";
import { FeatureProvenance } from "./FeatureProvenance";
import { MassProperties } from "./MassProperties";

type InspectorTab = "inspect" | "params";

/** Props for {@link InspectorPanel}. */
export interface InspectorPanelProps {
  /** Parameters panel rendered as the second tab (integration: `<ParamsPanel/>`). */
  readonly paramsSlot?: ReactNode;
  /** Panel title; defaults to the i18n key `inspect.inspector`. */
  readonly title?: string;
  readonly defaultTab?: InspectorTab;
  /** Render without the `Panel` chrome (the shell owns the dock header). */
  readonly embedded?: boolean;
  readonly className?: string;
}

/** Right-dock property inspector. */
export function InspectorPanel({
  paramsSlot,
  title,
  defaultTab = "inspect",
  embedded = false,
  className,
}: InspectorPanelProps) {
  const t = useT();
  const text = useUiText();

  const steps = useCadStore((state) => state.steps);
  const activeStepIndex = useCadStore((state) => state.activeStepIndex);
  const selectedFaceIds = useCadStore((state) => state.selectedFaceIds);
  const toggleSelectedFaceId = useCadStore((state) => state.toggleSelectedFaceId);
  const pendingBackendSync = useCadStore((state) => state.pendingBackendSync);

  const selectedEdgeIds = useInspectorSelectionStore((state) => state.selectedEdgeIds);
  const toggleSelectedEdge = useInspectorSelectionStore((state) => state.toggleSelectedEdge);

  const [tab, setTab] = useState<InspectorTab>(defaultTab);

  /**
   * External sub-tab requests (W9 / A2-D2). The 「检查 > 参数」command could
   * previously only focus the dock — a real click produced no visible change.
   * The command layer now requests the sub-tab through this store.
   */
  const requestedTab = useInspectorTabStore((state) => state.requested);
  const tabRevision = useInspectorTabStore((state) => state.revision);
  useEffect(() => {
    if (tabRevision > 0) setTab(requestedTab);
  }, [requestedTab, tabRevision]);

  const view = useMemo(
    () => selectActiveSnapshot({ steps, activeStepIndex }),
    [steps, activeStepIndex]
  );
  const faceView = useMemo(
    () => selectSelectedFaces(selectedFaceIds, view.snapshot),
    [selectedFaceIds, view.snapshot]
  );
  const edgeView = useMemo(
    () => selectSelectedEdges(selectedEdgeIds, view.snapshot),
    [selectedEdgeIds, view.snapshot]
  );
  const faceAggregate = useMemo(() => aggregateFaces(faceView.faces), [faceView.faces]);
  const edgeAggregate = useMemo(() => aggregateEdges(edgeView.edges), [edgeView.edges]);
  const provenance = useMemo(
    () => selectProvenanceEntries(steps, faceAggregate.provenanceFeatures),
    [steps, faceAggregate.provenanceFeatures]
  );

  const selectionCount = selectedFaceIds.length + selectedEdgeIds.length;
  const hasSelection = selectionCount > 0;
  const hasParams = Boolean(paramsSlot);
  const tabItems = [
    { id: "inspect", label: t("inspect.properties") },
    ...(hasParams ? [{ id: "params", label: t("inspect.parameters") }] : []),
  ];

  const inspectContent = (
    <div
      data-testid="inspector-content"
      className="flex min-w-0 flex-col gap-3 p-2"
    >
      {pendingBackendSync ? (
        <p
          role="status"
          aria-live="polite"
          className="rounded-control bg-status-orange/10 px-2 py-1 text-caption2 text-status-orange"
        >
          {text(
            "重建中…属性元数据可能仍来自上一次评估结果。",
            "Rebuilding… property metadata may still come from the previous evaluation result."
          )}
        </p>
      ) : null}

      {!hasSelection ? (
        <EmptyState
          icon={PanelRight}
          title={text("未选择对象", "Nothing selected")}
          description={text(
            "在视口中点选面/边，或从特征树选择。",
            "Pick a face or edge in the viewport, or select from the feature tree."
          )}
        />
      ) : null}

      {hasSelection ? (
        <InspectorSection
          title={text("选择摘要", "Selection")}
          count={selectionCount}
          countTitle={text("已选对象数", "Selected objects")}
          testId="selection-section"
        >
          <SelectionSummary
            faces={faceView.faces}
            edges={edgeView.edges}
            faceAggregate={faceAggregate}
            edgeAggregate={edgeAggregate}
            missingFaceIds={faceView.missingIds}
            missingEdgeIds={edgeView.missingIds}
          />
        </InspectorSection>
      ) : null}

      {hasSelection ? (
        <InspectorSection
          title={text("几何属性", "Geometry")}
          count={faceView.faces.length + edgeView.edges.length}
          testId="geometry-section"
        >
          {view.snapshot ? null : (
            <p
              data-testid="snapshot-unavailable"
              className="rounded-control bg-status-orange/10 px-1.5 py-1 text-caption2 text-status-orange"
            >
              {text(
                "不可用（活动步骤快照尚未返回：模型可能正在评估，或尚未连接内核）。",
                "Unavailable (the active step snapshot has not arrived: the model may still be evaluating, or the kernel is not connected)."
              )}
            </p>
          )}
          <FaceDetails
            faces={faceView.faces}
            missingFaceIds={faceView.missingIds}
            selectedFaceIds={selectedFaceIds}
            onToggleFace={toggleSelectedFaceId}
          />
          {faceView.faces.length > 0 && edgeView.edges.length > 0 ? (
            <div className="border-t border-separator/50" />
          ) : null}
          <EdgeDetails
            edges={edgeView.edges}
            missingEdgeIds={edgeView.missingIds}
            selectedEdgeIds={selectedEdgeIds}
            onToggleEdge={toggleSelectedEdge}
          />
        </InspectorSection>
      ) : null}

      {hasSelection ? (
        <InspectorSection
          title={text("特征 / 来源", "Feature / Provenance")}
          testId="provenance-section"
        >
          {faceView.faces.length > 0 ? (
            <FeatureProvenance entries={provenance} />
          ) : (
            <p className="text-caption2 text-ink-3">
              {text(
                "边契约（EdgeMetadataContract）不含 provenance_feature，因此不显示边缘来源特征；面选择可显示来源。",
                "The edge contract (EdgeMetadataContract) has no provenance_feature, so edge provenance is not shown; select a face to see provenance."
              )}
            </p>
          )}
        </InspectorSection>
      ) : null}

      <MassProperties
        snapshot={view.snapshot}
        activeStepIndex={view.activeStepIndex}
        stepCount={view.stepCount}
      />
    </div>
  );

  const tabsAndPanels = hasParams ? (
    <>
      <Tabs
        items={tabItems}
        value={tab}
        onChange={(id) => setTab(id === "params" ? "params" : "inspect")}
        ariaLabel={t("a11y.tabs")}
        idBase="inspector-tabs"
        size="sm"
      />
      <TabPanel id="inspect" activeId={tab} idBase="inspector-tabs">
        {inspectContent}
      </TabPanel>
      <TabPanel id="params" activeId={tab} idBase="inspector-tabs">
        <div className="min-h-0 p-2">{paramsSlot}</div>
      </TabPanel>
    </>
  ) : (
    <div className="min-h-0 flex-1 overflow-auto">{inspectContent}</div>
  );

  if (embedded) {
    return (
      <div className={cn("flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden", className)}>
        {tabsAndPanels}
      </div>
    );
  }

  return (
    <Panel
      title={title ?? t("inspect.inspector")}
      icon={PanelRight}
      padded={false}
      className={cn("h-full", className)}
      bodyClassName="flex min-h-0 flex-col"
      actions={
        selectionCount > 0 ? (
          <Badge variant="neutral" title={text("已选对象数", "Selected objects")}>
            {selectionCount}
          </Badge>
        ) : null
      }
    >
      {tabsAndPanels}
    </Panel>
  );
}
