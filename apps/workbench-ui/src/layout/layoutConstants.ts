/**
 * AETHER-CAD · Layout-memory schema version (WP-G1)
 * ---------------------------------------------------------------------------
 * Kept in its own module so `panelMemory.ts` and `uiStore.ts` can share one
 * literal without importing each other (no runtime import cycle).
 */

/** Bump only when the persisted shape changes in an incompatible way. */
export const LAYOUT_MEMORY_VERSION = 1 as const;

/** Persisted schema version type. */
export type LayoutMemoryVersion = typeof LAYOUT_MEMORY_VERSION;
