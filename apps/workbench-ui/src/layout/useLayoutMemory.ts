/**
 * AETHER-CAD · Layout-memory wiring (WP-G1)
 * ============================================================================
 * Two responsibilities kept out of the presentational components:
 *
 *  `useLayoutMemorySync(storage?)`
 *    - hydrates `uiStore` from `aether.ui.layout` **during the first render**
 *      (synchronous, so the first paint already has the remembered widths and
 *      collapsed docks — no layout flash),
 *    - subscribes to future UI-state changes and persists the layout subset
 *      (deduplicated by `layoutMemoryEquals`, best-effort storage).
 *
 *  `useDensityAttribute()`
 *    - mirrors `uiStore.density` onto `<html data-density="compact|regular">`
 *      so later WPs can style against it; the shell itself also maps density to
 *      row/button heights through `densityMetrics()`.
 *
 * Both hooks are mount-time only; they never throw when storage is blocked.
 * ============================================================================
 */
import { useEffect, useState } from "react";
import {
  layoutMemoryEquals,
  readLayoutMemory,
  writeLayoutMemory,
  type LayoutStorage,
} from "./panelMemory";
import { useUiStore, selectDensity } from "../store/uiStore";

/**
 * Hydrate once, persist forever.
 *
 * Hydration happens in a `useState` initializer on purpose: it is synchronous
 * and runs before the first paint, which is exactly what layout memory needs
 * (an effect would paint the default widths first, then jump).
 */
export function useLayoutMemorySync(storage?: LayoutStorage | null): void {
  useState(() => {
    useUiStore.getState().hydrateLayout(readLayoutMemory(storage));
    return true;
  });

  useEffect(() => {
    let last = useUiStore.getState().toLayoutMemory();
    // Persist the hydrated state once so a first launch creates the key and a
    // later launch repairs a partially written entry.
    writeLayoutMemory(last, storage);

    return useUiStore.subscribe((state) => {
      const next = state.toLayoutMemory();
      if (layoutMemoryEquals(next, last)) return;
      last = next;
      writeLayoutMemory(next, storage);
    });
  }, [storage]);
}

/** Mirror the density preference onto the document root. */
export function useDensityAttribute(): void {
  const density = useUiStore(selectDensity);

  useEffect(() => {
    if (typeof document === "undefined") return undefined;
    const root = document.documentElement;
    root.dataset.density = density;
    return () => {
      delete root.dataset.density;
    };
  }, [density]);
}
