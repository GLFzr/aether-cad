/**
 * AETHER-CAD · WP-G4 · RollbackBar
 * ============================================================================
 * Industrial rollback bar (03 §4.3). Two *different* semantics live here and
 * are never conflated in the copy:
 *
 *  - **R1 查看回滚** — click/drag the bar: sets `activeStepIndex` only (the
 *    viewport shows that snapshot); the document is untouched.
 *  - **R2 语义回滚（预览）** — "回滚到此处（预览）": truncates the DSL at the
 *    step's `source_span.end_byte` and calls the kernel through
 *    `cadStore.syncWithBackend`, i.e. a **real re-evaluation**. The document
 *    field `sourceCode` is not modified; the previous snapshot chain is kept as
 *    a backup and "退出预览" restores it.
 *
 * Keyboard: the bar is a `role="slider"` (aria-valuenow / aria-valuetext) with
 * ←/→/Home/End; every step tick is a real button for direct selection.
 */
import {
  useCallback,
  useRef,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { ChevronLeft, ChevronRight, Play, RotateCcw, Undo2 } from "lucide-react";

import { Button, cn } from "../../components/primitives";
import type { ConstructiveStepSnapshot } from "../../types/contracts";
import { TREE_COPY } from "./labels";
import type { RollbackPreviewState } from "./useFeatureTree";

/** Props for {@link RollbackBar}. */
export interface RollbackBarProps {
  readonly steps: readonly ConstructiveStepSnapshot[];
  readonly activeIndex: number;
  readonly preview: RollbackPreviewState;
  readonly previewDisabledReason: string | null;
  readonly onActivate: (index: number) => void;
  readonly onStartPreview: (index: number) => void;
  readonly onExitPreview: () => void;
}

/** Fraction (0…1) of the track that maps to a step index. */
function indexFromFraction(fraction: number, count: number): number {
  if (count <= 0) return 0;
  if (!Number.isFinite(fraction)) return 0;
  const clamped = Math.min(1, Math.max(0, fraction));
  return Math.min(count - 1, Math.round(clamped * (count - 1)));
}

/** Rollback bar: view-rollback slider + preview-rollback action. */
export function RollbackBar({
  steps,
  activeIndex,
  preview,
  previewDisabledReason,
  onActivate,
  onStartPreview,
  onExitPreview,
}: RollbackBarProps) {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const draggingRef = useRef(false);
  const count = steps.length;
  const isPreviewing = preview.status === "active" || preview.status === "running";
  const previewTarget =
    preview.status === "active" || preview.status === "running" || preview.status === "error"
      ? preview.targetIndex
      : activeIndex;

  const indexFromPointer = useCallback(
    (clientX: number): number | null => {
      const rect = trackRef.current?.getBoundingClientRect();
      // jsdom has no layout: ignore pointer math instead of inventing an index.
      if (!rect || rect.width <= 0 || count <= 0) return null;
      return indexFromFraction((clientX - rect.left) / rect.width, count);
    },
    [count]
  );

  const handlePointerDown = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      const index = indexFromPointer(event.clientX);
      if (index === null) return;
      draggingRef.current = true;
      event.currentTarget.setPointerCapture?.(event.pointerId);
      onActivate(index);
    },
    [indexFromPointer, onActivate]
  );

  const handlePointerMove = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      if (!draggingRef.current) return;
      const index = indexFromPointer(event.clientX);
      if (index === null) return;
      onActivate(index);
    },
    [indexFromPointer, onActivate]
  );

  const handlePointerUp = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    draggingRef.current = false;
    if (event.currentTarget.hasPointerCapture?.(event.pointerId)) {
      event.currentTarget.releasePointerCapture?.(event.pointerId);
    }
  }, []);

  const handleKeyDown = useCallback(
    (event: ReactKeyboardEvent<HTMLDivElement>) => {
      if (count === 0) return;
      let next: number | null = null;
      switch (event.key) {
        case "ArrowLeft":
        case "ArrowDown":
          next = Math.max(0, activeIndex - 1);
          break;
        case "ArrowRight":
        case "ArrowUp":
          next = Math.min(count - 1, activeIndex + 1);
          break;
        case "Home":
          next = 0;
          break;
        case "End":
          next = count - 1;
          break;
        default:
          return;
      }
      event.preventDefault();
      onActivate(next);
    },
    [activeIndex, count, onActivate]
  );

  const previewDisabled = previewDisabledReason !== null || isPreviewing;

  return (
    <div
      data-testid="rollback-bar"
      data-preview-status={preview.status}
      className="flex flex-col gap-1 border-y border-separator bg-surface-2/70 px-1.5 py-1"
    >
      <div className="flex items-center gap-1.5">
        <span className="shrink-0 font-mono text-caption2 uppercase tracking-wide text-ink-3">
          {TREE_COPY.rollbackLabel}
        </span>
        <div
          ref={trackRef}
          role="slider"
          aria-label={TREE_COPY.rollbackLabel}
          aria-valuemin={0}
          aria-valuemax={Math.max(0, count - 1)}
          aria-valuenow={activeIndex}
          aria-valuetext={TREE_COPY.rollbackValueText(activeIndex + 1, Math.max(1, count))}
          aria-orientation="horizontal"
          tabIndex={count === 0 ? -1 : 0}
          data-testid="rollback-track"
          onKeyDown={handleKeyDown}
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          onPointerCancel={handlePointerUp}
          className="group relative flex h-5 min-w-0 flex-1 cursor-pointer touch-none items-center gap-0.5 rounded-control-sm border border-separator bg-fill-press px-1"
        >
          {steps.map((step, index) => (
            <button
              key={`${step.step_index}-${index}`}
              type="button"
              data-testid="rollback-tick"
              data-step-index={index}
              aria-label={`回滚到第 ${index + 1} 步`}
              aria-pressed={index === activeIndex}
              tabIndex={-1}
              onClick={(event) => {
                event.stopPropagation();
                onActivate(index);
              }}
              className={cn(
                "h-1.5 min-w-0 flex-1 rounded-full transition-colors duration-fast",
                index <= activeIndex ? "bg-accent/80" : "bg-separator",
                index === activeIndex && "ring-2 ring-accent/40"
              )}
            />
          ))}
          {count === 0 ? <span className="text-caption2 text-ink-4">—</span> : null}
        </div>
        <span
          data-testid="rollback-readout"
          className="shrink-0 font-mono text-caption2 tabular-nums text-ink-3"
        >
          {count === 0 ? "0/0" : `${activeIndex + 1}/${count}`}
        </span>
        <Button
          size="sm"
          variant="ghost"
          aria-label="上一回滚位置"
          disabled={count === 0 || activeIndex <= 0}
          onClick={() => onActivate(activeIndex - 1)}
          className="h-4 w-4 shrink-0 px-0"
        >
          <ChevronLeft className="h-3 w-3" aria-hidden="true" />
        </Button>
        <Button
          size="sm"
          variant="ghost"
          aria-label="下一回滚位置"
          disabled={count === 0 || activeIndex >= count - 1}
          onClick={() => onActivate(activeIndex + 1)}
          className="h-4 w-4 shrink-0 px-0"
        >
          <ChevronRight className="h-3 w-3" aria-hidden="true" />
        </Button>
      </div>

      <div className="flex items-center gap-1.5">
        {preview.status === "active" ? (
          <Button
            size="sm"
            variant="secondary"
            icon={Undo2}
            onClick={onExitPreview}
            data-testid="rollback-exit-preview"
            title={TREE_COPY.previewExitHint}
          >
            {TREE_COPY.previewExit}
          </Button>
        ) : (
          <Button
            size="sm"
            variant="secondary"
            icon={isPreviewing ? RotateCcw : Play}
            loading={preview.status === "running"}
            disabled={previewDisabled}
            onClick={() => onStartPreview(activeIndex)}
            title={previewDisabledReason ?? TREE_COPY.previewHint}
            aria-describedby="rollback-preview-reason"
            data-testid="rollback-preview"
          >
            {TREE_COPY.previewAction}
          </Button>
        )}
        <span
          id="rollback-preview-reason"
          data-testid="rollback-preview-reason"
          title={previewDisabledReason ?? TREE_COPY.previewHint}
          aria-live="polite"
          className={cn(
            "min-w-0 flex-1 truncate text-caption2",
            previewDisabledReason ? "text-ink-3" : "text-ink-4"
          )}
        >
          {preview.status === "error"
            ? `${TREE_COPY.previewFailed}：${preview.message}`
            : previewDisabledReason ?? TREE_COPY.rollbackHint}
        </span>
        <span className="shrink-0 font-mono text-caption2 text-ink-4">
          {isPreviewing ? "预览" : "查看"}
        </span>
      </div>

      {preview.status === "active" ? (
        <p className="text-caption2 text-status-orange" data-testid="rollback-preview-target">
          {TREE_COPY.previewActiveDetail(previewTarget + 1, methodLabel(preview.method))}
        </p>
      ) : null}
    </div>
  );
}

function methodLabel(method: "byte" | "line"): string {
  return method === "byte" ? TREE_COPY.previewByteMethod : TREE_COPY.previewLineMethod;
}
