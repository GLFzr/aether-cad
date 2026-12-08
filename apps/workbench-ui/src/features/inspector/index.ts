/**
 * AETHER-CAD · Inspector barrel (WP-G5)
 * ============================================================================
 * Single import surface for the shell / integration work package:
 *
 *   import { InspectorPanel } from "../features/inspector";
 *
 * Mount it in the right dock; pass `<ParamsPanel/>` as `paramsSlot` to get the
 * IA's "属性 / 参数" tab pair. See WP-G5 REPORT §9 for the integration contract.
 */
export { InspectorPanel } from "./InspectorPanel";
export type { InspectorPanelProps } from "./InspectorPanel";

export { SelectionSummary } from "./SelectionSummary";
export type { SelectionSummaryProps } from "./SelectionSummary";

export { FaceDetails, FacePropertyGrid } from "./FaceDetails";
export type { FaceDetailsProps } from "./FaceDetails";

export { EdgeDetails, EdgePropertyGrid } from "./EdgeDetails";
export type { EdgeDetailsProps } from "./EdgeDetails";

export { FeatureProvenance } from "./FeatureProvenance";
export type { FeatureProvenanceProps } from "./FeatureProvenance";

export { MassProperties } from "./MassProperties";
export type { MassPropertiesProps } from "./MassProperties";

export { InspectorSection } from "./InspectorSection";
export type { InspectorSectionProps } from "./InspectorSection";

export {
  useInspectorSelectionStore,
  resetInspectorSelection,
} from "./store/selectionStore";
export type { InspectorSelectionState } from "./store/selectionStore";

export {
  aggregateEdges,
  aggregateFaces,
  convexityKey,
  selectActiveSnapshot,
  selectProvenanceEntries,
  selectSelectedEdges,
  selectSelectedFaces,
  surfaceKindKey,
} from "./selectors";
export type {
  ActiveSnapshotView,
  ConvexityKey,
  EdgeAggregate,
  FaceAggregate,
  KindCount,
  ProvenanceEntry,
  SelectedEdgeView,
  SelectedFaceView,
  SurfaceKindKey,
} from "./selectors";

export {
  hasNoMassChannel,
  readSnapshotMassFields,
} from "./snapshotExtras";
export type {
  InertiaTensorKgM2,
  MassPropertyAccuracy,
  MaterialDensitySource,
  SnapshotMassFields,
} from "./snapshotExtras";

export {
  CONVEXITY_LABELS,
  DENSITY_SOURCE_LABELS,
  MASS_ACCURACY_LABELS,
  OP_KIND_LABELS,
  SURFACE_KIND_LABELS,
  resolveLabel,
} from "./labels";
export type { LabelPair, TextFn } from "./labels";
