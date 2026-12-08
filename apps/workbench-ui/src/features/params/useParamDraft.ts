/**
 * AETHER-CAD · useParamDraft (WP-G5)
 * ============================================================================
 * The slider is a *continuous* control, but one evaluate is a full-program
 * rebuild (03 §5.4). Rows therefore keep a local draft while the user drags and
 * coalesce the drag into ONE `updateParameterValue` call:
 *
 *   slider change ─► local draft (immediate visual feedback)
 *                 ─► debounce ≥120 ms ─► commit (writes the source span, rebuilds)
 *   pointer up / blur (row calls `commit()`) ─► immediate flush of the draft
 *
 * Contract:
 *   - the store value stays the single source of truth; while the draft is
 *     dirty it wins for display, otherwise external value changes (evaluate
 *     result, undo) flow straight back into the draft,
 *   - the draft is clamped to the contract's slider range (the same range the
 *     slider shows — labelled "非规格边界" in the UI),
 *   - `commit()` is idempotent: a flushed draft is never submitted twice, and a
 *     draft equal to the current store value is dropped.
 */
import { useCallback, useEffect, useRef, useState } from "react";

/** Minimum debounce between slider changes and the store write (plan: ≥120 ms). */
export const PARAM_SLIDER_DEBOUNCE_MS = 120;

/** Options for {@link useParamDraft}. */
export interface UseParamDraftOptions {
  /** Current store value of the parameter. */
  readonly value: number;
  /** Contract slider minimum (NOT a spec limit, see 05 §6.2 H10). */
  readonly min: number;
  /** Contract slider maximum (NOT a spec limit). */
  readonly max: number;
  /** Debounce in milliseconds; defaults to {@link PARAM_SLIDER_DEBOUNCE_MS}. */
  readonly debounceMs?: number;
  /** Called exactly once per coalesced drag with the final draft value. */
  readonly onCommit: (value: number) => void;
}

/** Public surface of {@link useParamDraft}. */
export interface ParamDraftApi {
  /** Value to paint in the slider (draft while dirty, store value otherwise). */
  readonly draftValue: number;
  /** True while the draft has not been committed. */
  readonly isDirty: boolean;
  /** Slider change handler: updates the draft and schedules the commit. */
  readonly setDraftValue: (next: number) => void;
  /** Flush the pending draft immediately (pointer up / blur / Enter). */
  readonly commit: () => void;
}

/**
 * Debounced parameter draft shared by the slider and the numeric input.
 * The numeric input does NOT use the draft (it commits on Enter/blur through
 * the primitive's own one-shot semantics); only the drag path is coalesced.
 */
export function useParamDraft(options: UseParamDraftOptions): ParamDraftApi {
  const { value, min, max, debounceMs = PARAM_SLIDER_DEBOUNCE_MS, onCommit } = options;

  const [draftValue, setDraftValueState] = useState(value);
  const [isDirty, setIsDirty] = useState(false);

  const draftRef = useRef(value);
  const dirtyRef = useRef(false);
  const valueRef = useRef(value);
  const timerRef = useRef<number | null>(null);
  const onCommitRef = useRef(onCommit);
  const mountedRef = useRef(true);

  valueRef.current = value;
  onCommitRef.current = onCommit;

  const clearTimer = useCallback(() => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }, []);

  const flush = useCallback(() => {
    clearTimer();
    if (!dirtyRef.current) return;
    dirtyRef.current = false;
    if (mountedRef.current) setIsDirty(false);
    const next = draftRef.current;
    // A draft that lands back on the store value is not a transaction.
    if (Math.abs(next - valueRef.current) <= 1e-9) return;
    onCommitRef.current(next);
  }, [clearTimer]);

  // External value changes (rebuild, undo, reset) win only while NOT dragging.
  useEffect(() => {
    if (dirtyRef.current) return;
    draftRef.current = value;
    setDraftValueState(value);
  }, [value]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      // Never drop a drag on the floor: flush the last draft on unmount.
      flush();
    };
  }, [flush]);

  const setDraftValue = useCallback(
    (next: number) => {
      if (!Number.isFinite(next)) return;
      const clamped = Math.max(min, Math.min(max, next));
      draftRef.current = clamped;
      dirtyRef.current = true;
      setDraftValueState(clamped);
      setIsDirty(true);
      clearTimer();
      timerRef.current = window.setTimeout(() => {
        timerRef.current = null;
        flush();
      }, Math.max(0, debounceMs));
    },
    [clearTimer, debounceMs, flush, max, min]
  );

  const commit = useCallback(() => flush(), [flush]);

  return { draftValue, isDirty, setDraftValue, commit };
}
