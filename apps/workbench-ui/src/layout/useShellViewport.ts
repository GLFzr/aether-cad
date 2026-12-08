/**
 * AETHER-CAD · Shell viewport hook (WP-G1)
 * ============================================================================
 * The shell is responsive in two ways that do not depend on CSS layout:
 *   1. docks clamp with `clamp(min, ratio·vw, max)` (03 §1.4),
 *   2. below 760px both docks auto-collapse so the 480×320 viewport survives.
 *
 * jsdom has no layout, so the hook reads `window.innerWidth/innerHeight`
 * directly and falls back to 1440×900 when unavailable (see `shellMetrics`).
 * ============================================================================
 */
import { useEffect, useState } from "react";
import { readViewportSize, type ShellViewportSize } from "./shellMetrics";

/** Live window size, updated on resize (guarded for non-DOM environments). */
export function useShellViewport(): ShellViewportSize {
  const [size, setSize] = useState<ShellViewportSize>(() => readViewportSize());

  useEffect(() => {
    if (typeof window === "undefined") return undefined;
    const onResize = () => setSize(readViewportSize());
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  return size;
}
