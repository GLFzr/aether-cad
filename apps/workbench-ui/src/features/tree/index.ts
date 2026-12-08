/**
 * AETHER-CAD · WP-G4 · Feature-tree barrel (single import surface for G1/G2/Lead)
 * ============================================================================
 * Exports the panel, its slot-ready wrapper (G1 `registerPanel`), the state hook
 * and the pure model helpers used by the timeline and by tests.
 */
export { FeatureTreePanel } from "./FeatureTreePanel";
export type { FeatureTreePanelProps } from "./FeatureTreePanel";
export { FeatureTreeSlotPanel } from "./FeatureTreeSlotPanel";
export { useFeatureTree, restoreSnapshotBackup } from "./useFeatureTree";
export type {
  CadSnapshotBackup,
  FeatureTreeModel,
  PreviewEngine,
  RollbackPreviewState,
  UseFeatureTreeOptions,
} from "./useFeatureTree";
export { TreeRow } from "./TreeRow";
export { TreeToolbar } from "./TreeToolbar";
export { RollbackBar } from "./RollbackBar";
export {
  OP_KIND_META,
  VOLUME_DELTA_SPEC,
  buildTreeRows,
  describeOpKind,
  filterTreeRows,
  formatVolumeDelta,
  highestRollbackIndex,
  ordinalLabel,
  resolveStepStatus,
  spanContainsLine,
  stepIndexForLine,
  summarizeSteps,
  truncateSourceAtStep,
  volumeDeltaSign,
} from "./model";
export type {
  OpKindMeta,
  SourceTruncation,
  StepStatusInfo,
  StepSummary,
  TreeRowData,
  TruncationMethod,
} from "./model";
export {
  focusFeatureTreeFilter,
  getFeatureTreeFilterController,
  registerFeatureTreeFilterController,
} from "./filterApi";
export type { FeatureTreeFilterController } from "./filterApi";
export { TREE_COPY } from "./labels";
