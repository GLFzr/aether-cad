/**
 * AETHER-CAD · Inspector edge selection (WP-G5, temporary local channel)
 * ============================================================================
 * `cadStore` (frozen for this wave) only owns FACE selection:
 * `selectedFaceIds` + `toggleSelectedFaceId`. Edge selection has no slice yet.
 *
 * To keep the inspector honest and useful without touching the frozen store,
 * G5 owns a tiny local selection store for EDGES. Integration contract:
 *
 *   - the viewport picker (WP-G3) calls `toggleSelectedEdge(id)` when an edge is
 *     picked; the inspector then shows that edge's metadata,
 *   - when the viewport store grows an edge-selection slice (G3/G7), this store
 *     should be deleted and the inspector switched to that slice — the shape is
 *     intentionally identical (`selectedEdgeIds` / `toggleSelectedEdge`),
 *   - nothing here writes the model, the source or the kernel state.
 */
import { create } from "zustand";

/** Edge-selection slice consumed by the inspector. */
export interface InspectorSelectionState {
  readonly selectedEdgeIds: number[];
  /** Add the edge when absent, remove it when present. */
  readonly toggleSelectedEdge: (edgeId: number) => void;
  readonly setSelectedEdgeIds: (edgeIds: readonly number[]) => void;
  /** Clear only the edge selection (face selection lives in `cadStore`). */
  readonly clearEdgeSelection: () => void;
}

/** Local edge-selection store (see module header for the integration plan). */
export const useInspectorSelectionStore = create<InspectorSelectionState>((set) => ({
  selectedEdgeIds: [],
  toggleSelectedEdge: (edgeId) =>
    set((state) => ({
      selectedEdgeIds: state.selectedEdgeIds.includes(edgeId)
        ? state.selectedEdgeIds.filter((id) => id !== edgeId)
        : [...state.selectedEdgeIds, edgeId],
    })),
  setSelectedEdgeIds: (edgeIds) => set({ selectedEdgeIds: [...edgeIds] }),
  clearEdgeSelection: () => set({ selectedEdgeIds: [] }),
}));

/** Reset the local edge selection (tests / document close). */
export function resetInspectorSelection(): void {
  useInspectorSelectionStore.setState({ selectedEdgeIds: [] });
}
