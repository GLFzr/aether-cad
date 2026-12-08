/**
 * AETHER-CAD · WP-G4 · `useFeatureTree`
 * ============================================================================
 * Stateful projection of `cadStore.steps` for the design-history panel:
 *
 *  - derived rows (ordinal / icon / name / line / volume delta / status),
 *  - filter + group expansion,
 *  - **R1 view rollback** (`activeStepIndex`, no document change),
 *  - **R2 preview rollback** (03 §4.3 P0): truncate the DSL at the step's
 *    `source_span.end_byte`, send it through `cadStore.syncWithBackend` so the
 *    kernel really re-evaluates, and keep the original snapshot chain as a
 *    restorable backup. The document (`sourceCode`) is never written; the UI
 *    labels the state "预览（未修改文档）" and never hides the way back.
 *
 * No second copy of the document is kept here: rows derive from the store and
 * the editor reads `sourceCode` directly (G4 quality rule).
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import {
  useCadStore,
  type BackendStatus,
  type CadStoreState,
} from "../../store/cadStore";
import type {
  ConstructiveStepSnapshot,
  UiParameterContract,
} from "../../types/contracts";
import { focusSpan, subscribeCursorLine } from "../editor/spanLink";
import { TREE_COPY } from "./labels";
import {
  buildTreeRows,
  filterTreeRows,
  highestRollbackIndex,
  summarizeSteps,
  truncateSourceAtStep,
  type StepSummary,
  type TreeRowData,
  type TruncationMethod,
} from "./model";

/** Everything needed to put the snapshot chain back exactly as it was. */
export interface CadSnapshotBackup {
  readonly steps: ConstructiveStepSnapshot[];
  readonly parameters: UiParameterContract[];
  readonly activeStepIndex: number;
  readonly backendStatus: BackendStatus;
  readonly pendingBackendSync: boolean;
  readonly lastError: string | null;
  readonly geometryRevision: number;
  readonly activeDecodedMesh: CadStoreState["activeDecodedMesh"];
  readonly activeDecodedMeshStepIndex: number | null;
  readonly meshLoading: boolean;
  readonly meshLoadError: string | null;
}

/** Which engine produced the preview re-evaluation (honesty copy). */
export type PreviewEngine = "kernel" | "mock";

/** Preview-rollback state machine. */
export type RollbackPreviewState =
  | { readonly status: "idle" }
  | { readonly status: "running"; readonly targetIndex: number }
  | {
      readonly status: "active";
      readonly targetIndex: number;
      readonly method: TruncationMethod;
      readonly keptLines: number;
      readonly engine: PreviewEngine;
      /** Snapshot chain to restore on exit. */
      readonly backup: CadSnapshotBackup;
      /** `sourceCode` signature the preview was computed from. */
      readonly sourceUsed: string;
      /** `steps` array identity produced by the preview (change detection). */
      readonly stepsAfterPreview: ConstructiveStepSnapshot[];
    }
  | {
      readonly status: "error";
      readonly targetIndex: number;
      readonly message: string;
    }
  | {
      readonly status: "stale";
      readonly targetIndex: number;
    };

/** Options accepted by {@link useFeatureTree}. */
export interface UseFeatureTreeOptions {
  /**
   * Optional integration seam for the viewport (Lead/G3 wires it): called after
   * a row activates a step, with the snapshot the viewport should display.
   * The panel never calls the viewport engine directly.
   */
  readonly onStepActivate?: (step: ConstructiveStepSnapshot) => void;
}

/** Return contract of {@link useFeatureTree}. */
export interface FeatureTreeModel {
  readonly rows: TreeRowData[];
  readonly allRows: TreeRowData[];
  readonly summary: StepSummary;
  readonly steps: ConstructiveStepSnapshot[];
  readonly activeStepIndex: number;
  readonly sourceCode: string;
  readonly pendingBackendSync: boolean;
  readonly filter: string;
  readonly setFilter: (value: string) => void;
  readonly baseExpanded: boolean;
  readonly setBaseExpanded: (expanded: boolean) => void;
  readonly expandAll: () => void;
  readonly collapseAll: () => void;
  readonly cursorLine: number | null;
  readonly preview: RollbackPreviewState;
  /** R1: move the view to a step (no document change). */
  readonly activateStep: (index: number) => void;
  /** Highest index that a preview rollback can truncate at. */
  readonly highestPreviewIndex: number;
  /** Why the preview button is disabled for the current active step. */
  readonly previewDisabledReason: string | null;
  /** R2: truncate + re-evaluate (real kernel recompute), document untouched. */
  readonly startPreview: (index: number) => Promise<void>;
  /** Restore the pre-preview snapshot chain. */
  readonly exitPreview: () => void;
}

const IDLE: RollbackPreviewState = { status: "idle" };

function captureBackup(): CadSnapshotBackup {
  const state = useCadStore.getState();
  return {
    steps: state.steps,
    parameters: state.parameters,
    activeStepIndex: state.activeStepIndex,
    backendStatus: state.backendStatus,
    pendingBackendSync: state.pendingBackendSync,
    lastError: state.lastError,
    geometryRevision: state.geometryRevision,
    activeDecodedMesh: state.activeDecodedMesh,
    activeDecodedMeshStepIndex: state.activeDecodedMeshStepIndex,
    meshLoading: state.meshLoading,
    meshLoadError: state.meshLoadError,
  };
}

/** Put every field the preview touched back (never touches `sourceCode`). */
export function restoreSnapshotBackup(backup: CadSnapshotBackup): void {
  useCadStore.setState({
    steps: backup.steps,
    parameters: backup.parameters,
    activeStepIndex: backup.activeStepIndex,
    backendStatus: backup.backendStatus,
    pendingBackendSync: backup.pendingBackendSync,
    lastError: backup.lastError,
    geometryRevision: backup.geometryRevision,
    activeDecodedMesh: backup.activeDecodedMesh,
    activeDecodedMeshStepIndex: backup.activeDecodedMeshStepIndex,
    meshLoading: backup.meshLoading,
    meshLoadError: backup.meshLoadError,
  });
}

/**
 * Hook behind {@link FeatureTreePanel}. All state changes go through
 * `cadStore` actions (or `setState` for the preview restore, which has no
 * action in the frozen store contract).
 */
export function useFeatureTree(options: UseFeatureTreeOptions = {}): FeatureTreeModel {
  const { onStepActivate } = options;
  const steps = useCadStore((state) => state.steps);
  const activeStepIndex = useCadStore((state) => state.activeStepIndex);
  const sourceCode = useCadStore((state) => state.sourceCode);
  const pendingBackendSync = useCadStore((state) => state.pendingBackendSync);

  const [filter, setFilter] = useState("");
  const [baseExpanded, setBaseExpanded] = useState(true);
  const [cursorLine, setCursorLine] = useState<number | null>(null);
  const [preview, setPreview] = useState<RollbackPreviewState>(IDLE);

  const previewRef = useRef<RollbackPreviewState>(IDLE);
  previewRef.current = preview;

  // Tree highlights the step that owns the editor caret (03 §4.5 reverse link).
  useEffect(() => subscribeCursorLine(setCursorLine), []);

  const allRows = useMemo(
    () => buildTreeRows(steps, activeStepIndex, cursorLine),
    [steps, activeStepIndex, cursorLine]
  );
  const rows = useMemo(() => filterTreeRows(allRows, filter), [allRows, filter]);
  const summary = useMemo(() => summarizeSteps(steps), [steps]);

  const highestPreviewIndex = useMemo(() => highestRollbackIndex(steps), [steps]);

  const activateStep = useCallback(
    (index: number) => {
      const state = useCadStore.getState();
      const step = state.steps[index];
      state.setActiveStepIndex(index);
      if (!step) return;
      focusSpan({
        startLine: step.source_span.start_line,
        endLine: step.source_span.end_line,
        startByte: step.source_span.start_byte,
        endByte: step.source_span.end_byte,
      });
      onStepActivate?.(step);
    },
    [onStepActivate]
  );

  const previewDisabledReason = useMemo(() => {
    if (steps.length === 0) return "没有可回滚的步骤";
    if (preview.status === "running") return "预览重算进行中";
    if (preview.status === "active") return "已在预览中：请先退出预览";
    if (preview.status === "error") return "上一次预览失败：请重试或退出";
    if (activeStepIndex >= steps.length - 1) return "已在最后一步：截断后没有变化";
    return null;
  }, [steps.length, preview.status, activeStepIndex]);

  const startPreview = useCallback(async (index: number) => {
    const state = useCadStore.getState();
    if (state.steps.length === 0) return;
    if (index < 0 || index >= state.steps.length - 1) {
      setPreview({ status: "error", targetIndex: index, message: "该步之后没有可截断内容" });
      return;
    }
    if (previewRef.current.status === "running" || previewRef.current.status === "active") return;

    if (state.mockMode) {
      // Offline mock snapshots are fabricated: rebuilding them from a truncated
      // source would *look* like a real re-evaluation. Refuse instead (G4 P0-1).
      setPreview({
        status: "error",
        targetIndex: index,
        message: "离线模拟数据不支持回滚预览；连接内核后可用",
      });
      return;
    }

    const truncation = truncateSourceAtStep(state.sourceCode, state.steps, index);
    if (!truncation) {
      setPreview({
        status: "error",
        targetIndex: index,
        message: "该步与后续步骤共享同一条语句（多算子管道），暂不支持逐步预览截断",
      });
      return;
    }
    if (truncation.removedCharacters <= 0) {
      // The snapshot span does not cut anything out of the current source (e.g.
      // the offline mock provider fabricates byte spans, audit R-7). Refuse
      // instead of running a preview that changes nothing.
      setPreview({
        status: "error",
        targetIndex: index,
        message: TREE_COPY.previewNoSpan,
      });
      return;
    }

    const backup = captureBackup();
    const engine: PreviewEngine = state.mockMode ? "mock" : "kernel";
    setPreview({ status: "running", targetIndex: index });

    try {
      // Real re-evaluation through the store action (mock mode rebuilds the
      // offline snapshots; live mode POSTs /api/evaluate).
      await state.syncWithBackend(truncation.source);
    } catch (error) {
      setPreview({
        status: "error",
        targetIndex: index,
        message: error instanceof Error ? error.message : String(error),
      });
      return;
    }

    const after = useCadStore.getState();
    if (after.lastError || after.backendStatus === "error") {
      // `syncWithBackend` leaves `steps` untouched on failure → original state
      // is already intact; report the error instead of pretending it worked.
      setPreview({
        status: "error",
        targetIndex: index,
        message: after.lastError ?? "内核返回错误",
      });
      return;
    }

    const previewActive: RollbackPreviewState = {
      status: "active",
      targetIndex: index,
      method: truncation.method,
      keptLines: truncation.keptLines,
      engine,
      backup,
      sourceUsed: state.sourceCode,
      stepsAfterPreview: after.steps,
    };
    setPreview(previewActive);
    after.setActiveStepIndex(Math.min(index, Math.max(0, after.steps.length - 1)));
  }, []);

  const exitPreview = useCallback(() => {
    const current = previewRef.current;
    if (current.status !== "active") {
      setPreview(IDLE);
      return;
    }
    restoreSnapshotBackup(current.backup);
    setPreview(IDLE);
  }, []);

  // While a preview is active the source may change underneath us (typing,
  // parameter edit, external command). New evaluation owns the truth: if the
  // snapshot chain was replaced, keep it; if it is still the preview's chain,
  // restore the original chain so the tree never shows stale truncated steps.
  useEffect(() => {
    if (preview.status !== "active") return;
    if (preview.sourceUsed === sourceCode) return;
    const current = useCadStore.getState();
    if (current.steps === preview.stepsAfterPreview) {
      restoreSnapshotBackup(preview.backup);
    }
    setPreview({ status: "stale", targetIndex: preview.targetIndex });
  }, [sourceCode, preview, steps]);

  // Leaving the panel while a preview is showing must not leave the store in
  // the truncated state (the editor would show "full source / truncated steps").
  useEffect(() => {
    return () => {
      const current = previewRef.current;
      if (current.status === "active") {
        restoreSnapshotBackup(current.backup);
        previewRef.current = IDLE;
      }
    };
  }, []);

  const expandAll = useCallback(() => setBaseExpanded(true), []);
  const collapseAll = useCallback(() => setBaseExpanded(false), []);

  return {
    rows,
    allRows,
    summary,
    steps,
    activeStepIndex,
    sourceCode,
    pendingBackendSync,
    filter,
    setFilter,
    baseExpanded,
    setBaseExpanded,
    expandAll,
    collapseAll,
    cursorLine,
    preview,
    activateStep,
    highestPreviewIndex,
    previewDisabledReason,
    startPreview,
    exitPreview,
  };
}
