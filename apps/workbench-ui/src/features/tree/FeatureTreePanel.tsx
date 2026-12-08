/**
 * AETHER-CAD · WP-G4 · FeatureTreePanel
 * ============================================================================
 * The left-dock "设计历史" panel: the constructive snapshot chain rendered as an
 * industrial feature tree.
 *
 * Composition (03 §4):
 *   Panel title ("设计历史") + read-only badge
 *   TreeToolbar   — filter / expand / collapse / disabled edit actions
 *   preview banner— R2 preview state, never hidden, always restorable
 *   Base group    — 基准/原点 static nodes
 *   TreeRow × n   — step_index / op_kind / feature_name / L line / Δ volume / status
 *   RollbackBar   — R1 view rollback + R2 truncation preview, inline at the
 *                   active step so the rollback point is spatially obvious
 *
 * Empty / filtered-empty states are explicit and offer only actions that exist.
 */
import { useEffect, useRef, type ReactNode } from "react";
import { ChevronDown, ChevronRight, History, Layers, Loader2 } from "lucide-react";

import {
  Badge,
  Button,
  EmptyState,
  Panel,
  cn,
} from "../../components/primitives";
import { useT } from "../../i18n";
import { useCadStore } from "../../store/cadStore";
import type { ConstructiveStepSnapshot } from "../../types/contracts";
import { registerFeatureTreeFilterController } from "./filterApi";
import { TREE_COPY } from "./labels";
import { RollbackBar } from "./RollbackBar";
import { TreeRow } from "./TreeRow";
import { TreeToolbar } from "./TreeToolbar";
import { useFeatureTree } from "./useFeatureTree";

/** Props for {@link FeatureTreePanel}. */
export interface FeatureTreePanelProps {
  /** Extra classes for the Panel root. */
  readonly className?: string;
  /**
   * Viewport integration seam (Lead/G3): called with the snapshot the viewport
   * should display after a row click. WP-G4 never touches the viewport engine.
   */
  readonly onStepActivate?: (step: ConstructiveStepSnapshot) => void;
  /**
   * Render inside the G0 `Panel` chrome (default) or bare, for a host shell
   * that already provides one title row per dock.
   */
  readonly chrome?: boolean;
}

const BASE_NODES = [
  { id: "origin", label: TREE_COPY.baseOrigin },
  { id: "front", label: TREE_COPY.baseFrontPlane },
  { id: "top", label: TREE_COPY.baseTopPlane },
  { id: "right", label: TREE_COPY.baseRightPlane },
] as const;

/** Snapshot-chain feature tree (left dock). */
export function FeatureTreePanel({
  className,
  onStepActivate,
  chrome = true,
}: FeatureTreePanelProps) {
  const t = useT();
  const tree = useFeatureTree({ onStepActivate });

  const lastError = useCadStore((state) => state.lastError);
  const mockMode = useCadStore((state) => state.mockMode);
  const mockDataReady = useCadStore((state) => state.mockDataReady);
  const ensureMockDataLoaded = useCadStore((state) => state.ensureMockDataLoaded);

  // Bridge for G1's disabled title-row "过滤" button (layout/** is not G4's
  // write scope): the shell calls `focusFeatureTreeFilter()`; without a mounted
  // panel the call is a no-op so the button stays honestly disabled.
  const filterInputRef = useRef<HTMLInputElement | null>(null);
  const filterValueRef = useRef(tree.filter);
  filterValueRef.current = tree.filter;
  useEffect(
    () =>
      registerFeatureTreeFilterController({
        focus: () => filterInputRef.current?.focus(),
        hasFilter: () => filterValueRef.current.length > 0,
        clear: () => tree.setFilter(""),
      }),
    [tree.setFilter]
  );

  const previewBanner = renderPreviewBanner(tree, t("common.close"));
  const isEmpty = tree.steps.length === 0;
  const isFilteredEmpty = !isEmpty && tree.rows.length === 0;

  const body = (
    <div className="flex h-full min-h-0 flex-col">
      <TreeToolbar
        filter={tree.filter}
        onFilterChange={tree.setFilter}
        onExpandAll={tree.expandAll}
        onCollapseAll={tree.collapseAll}
        summary={tree.summary}
        inputRef={filterInputRef}
      />

      {previewBanner}

      {isEmpty ? (
        <div data-testid="tree-empty" className="flex min-h-0 flex-1 items-center justify-center">
          <EmptyState
            icon={History}
            title={TREE_COPY.emptyTitle}
            description={TREE_COPY.emptyDescription}
            actions={
              <>
                <Button
                  size="sm"
                  variant="secondary"
                  data-testid="tree-empty-load-mock"
                  disabled={!mockMode || mockDataReady}
                  title={
                    !mockMode || mockDataReady ? TREE_COPY.emptyLoadMockReason : TREE_COPY.emptyLoadMock
                  }
                  onClick={() => void ensureMockDataLoaded()}
                >
                  {TREE_COPY.emptyLoadMock}
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  data-testid="tree-empty-open-file"
                  disabled
                  title={TREE_COPY.emptyOpenFileReason}
                >
                  {TREE_COPY.emptyOpenFile}
                </Button>
              </>
            }
          />
        </div>
      ) : isFilteredEmpty ? (
        <div data-testid="tree-filter-empty" className="flex min-h-0 flex-1 items-center justify-center">
          <EmptyState
            compact
            icon={History}
            title={TREE_COPY.noMatchTitle}
            description={TREE_COPY.noMatchDescription}
            actions={
              <Button size="sm" variant="secondary" onClick={() => tree.setFilter("")}>
                {TREE_COPY.clearFilter}
              </Button>
            }
          />
        </div>
      ) : (
        <div
          data-testid="feature-tree-list"
          role="list"
          aria-label={t("inspect.tree")}
          className="min-h-0 flex-1 overflow-y-auto overflow-x-hidden px-1 py-0.5"
        >
          {/* 基准/原点: static reference nodes, not part of the snapshot chain. */}
          <div role="listitem" data-testid="tree-base-group">
            <button
              type="button"
              data-testid="tree-base-toggle"
              aria-expanded={tree.baseExpanded}
              onClick={() => tree.setBaseExpanded(!tree.baseExpanded)}
              className="flex h-row w-full items-center gap-1 rounded-control-sm px-1.5 text-left text-ink-2 hover:bg-fill-hover"
            >
              {tree.baseExpanded ? (
                <ChevronDown className="h-3 w-3 shrink-0 text-ink-3" aria-hidden="true" />
              ) : (
                <ChevronRight className="h-3 w-3 shrink-0 text-ink-3" aria-hidden="true" />
              )}
              <Layers className="h-3.5 w-3.5 shrink-0 text-ink-3" aria-hidden="true" />
              <span className="truncate text-caption font-medium">{TREE_COPY.baseGroup}</span>
            </button>
            {tree.baseExpanded
              ? BASE_NODES.map((node) => (
                  <div
                    key={node.id}
                    data-testid="tree-base-node"
                    data-node-id={node.id}
                    title={TREE_COPY.baseNodeTitle}
                    aria-disabled="true"
                    className="flex h-row items-center gap-1 pl-6 pr-1.5 text-caption text-ink-3 opacity-70"
                  >
                    <span className="truncate">{node.label}</span>
                  </div>
                ))
              : null}
          </div>

          {tree.rows.map((row) => (
            <div key={`${row.step.step_index}-${row.index}`} role="listitem">
              <TreeRow row={row} onActivate={tree.activateStep} />
              {row.index === tree.activeStepIndex ? (
                <RollbackBar
                  steps={tree.steps}
                  activeIndex={tree.activeStepIndex}
                  preview={tree.preview}
                  previewDisabledReason={tree.previewDisabledReason}
                  onActivate={tree.activateStep}
                  onStartPreview={(index) => {
                    void tree.startPreview(index);
                  }}
                  onExitPreview={tree.exitPreview}
                />
              ) : null}
            </div>
          ))}

          {/* Active step filtered out: keep the rollback bar reachable at the end. */}
          {tree.rows.every((row) => row.index !== tree.activeStepIndex) ? (
            <RollbackBar
              steps={tree.steps}
              activeIndex={tree.activeStepIndex}
              preview={tree.preview}
              previewDisabledReason={tree.previewDisabledReason}
              onActivate={tree.activateStep}
              onStartPreview={(index) => {
                void tree.startPreview(index);
              }}
              onExitPreview={tree.exitPreview}
            />
          ) : null}

          {/* Failed evaluation: the kernel produced no new snapshot. 03 §4.6 asks for
              an explicit failure node with a way back instead of silently keeping the
              previous chain (G4 review P1-4). Only shown outside rollback preview. */}
          {lastError !== null && tree.preview.status === "idle" ? (
            <div
              role="alert"
              data-testid="tree-failure-node"
              className="mx-1 mt-1 rounded-control border border-status-red/40 bg-status-red/10 px-2 py-1.5 text-caption"
            >
              <p className="font-medium text-status-red">{TREE_COPY.failureTitle}</p>
              <p className="mt-0.5 break-words text-caption2 text-ink-2" data-testid="tree-failure-message">
                {lastError}
              </p>
              <p className="mt-0.5 text-caption2 text-ink-3">{TREE_COPY.failureHint}</p>
              <div className="mt-1 flex gap-1">
                <Button
                  size="sm"
                  variant="secondary"
                  data-testid="tree-failure-retry"
                  onClick={() => void useCadStore.getState().syncWithBackend()}
                >
                  {TREE_COPY.failureRetry}
                </Button>
                {tree.steps.length > 0 ? (
                  <Button
                    size="sm"
                    variant="ghost"
                    data-testid="tree-failure-rollback"
                    onClick={() => tree.activateStep(tree.steps.length - 1)}
                  >
                    {TREE_COPY.failureRollback}
                  </Button>
                ) : null}
              </div>
            </div>
          ) : null}
        </div>
      )}
    </div>
  );

  if (!chrome) {
    return (
      <div data-testid="feature-tree-panel" className={cn("h-full min-h-0", className)}>
        {body}
      </div>
    );
  }

  return (
    <div data-testid="feature-tree-panel" className={cn("h-full min-h-0", className)}>
      <Panel
        title={t("inspect.tree")}
        icon={History}
        padded={false}
        bodyClassName="!overflow-hidden"
        className="h-full"
        actions={
          <>
            <span data-testid="tree-readonly-badge">
              <Badge size="sm" variant="neutral" title={TREE_COPY.readOnlyTitle}>
                {TREE_COPY.readOnlyBadge}
              </Badge>
            </span>
            <span className="font-mono text-caption2 tabular-nums text-ink-3">
              {tree.summary.total}
            </span>
          </>
        }
      >
        {body}
      </Panel>
    </div>
  );
}

/** R2 preview banner: state, exact truncation method, and the way back. */
function renderPreviewBanner(
  tree: ReturnType<typeof useFeatureTree>,
  dismissLabel: string
): ReactNode {
  const { preview } = tree;
  if (preview.status === "idle") return null;

  if (preview.status === "running") {
    return (
      <div
        data-testid="preview-banner"
        data-status="running"
        role="status"
        className="flex items-center gap-1.5 border-b border-separator bg-surface-2 px-2 py-1 text-caption text-status-orange"
      >
        <Loader2 className="h-3 w-3 animate-spin" aria-hidden="true" />
        <span className="truncate">{TREE_COPY.previewRunning}</span>
      </div>
    );
  }

  if (preview.status === "active") {
    const engineNote = preview.engine === "mock" ? "离线 mock：本地重建快照" : "内核 /api/evaluate：真实重算";
    return (
      <div
        data-testid="preview-banner"
        data-status="active"
        role="status"
        className="flex flex-col gap-1 border-b border-separator bg-status-orange/10 px-2 py-1"
      >
        <div className="flex items-center gap-1.5">
          <Badge size="sm" variant="warning" data-testid="preview-badge">
            {TREE_COPY.previewActive}
          </Badge>
          <span className="min-w-0 flex-1 truncate text-caption2 text-ink-2" title={engineNote}>
            {engineNote}
          </span>
          <Button
            size="sm"
            variant="secondary"
            onClick={tree.exitPreview}
            data-testid="preview-exit"
            title={TREE_COPY.previewExitHint}
          >
            {TREE_COPY.previewExit}
          </Button>
        </div>
        <p className="truncate text-caption2 text-ink-3">{TREE_COPY.previewWindow}</p>
      </div>
    );
  }

  if (preview.status === "error") {
    return (
      <div
        data-testid="preview-banner"
        data-status="error"
        role="alert"
        className="flex items-center gap-1.5 border-b border-separator bg-status-red/10 px-2 py-1 text-caption text-status-red"
      >
        <span className="min-w-0 flex-1 truncate" title={preview.message}>
          {TREE_COPY.previewFailed}：{preview.message}
        </span>
        <Button size="sm" variant="ghost" onClick={tree.exitPreview} data-testid="preview-dismiss">
          {dismissLabel}
        </Button>
      </div>
    );
  }

  return (
    <div
      data-testid="preview-banner"
      data-status="stale"
      role="status"
      className="flex items-center gap-1.5 border-b border-separator bg-surface-2 px-2 py-1 text-caption text-ink-2"
    >
      <span className="min-w-0 flex-1 truncate">{TREE_COPY.previewStale}</span>
      <Button size="sm" variant="ghost" onClick={tree.exitPreview} data-testid="preview-dismiss">
        {dismissLabel}
      </Button>
    </div>
  );
}
