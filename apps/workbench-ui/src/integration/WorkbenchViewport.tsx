/**
 * AETHER-CAD · WP-G7 integration · central viewport region
 * ============================================================================
 * The shell (G1) owns the layout; this module owns the *wiring* of the rewritten
 * viewport (G3) into it, and exposes the viewport's real capabilities to the
 * command layer (G2):
 *
 *   - `<Viewport3D/>` from `features/viewport` is mounted once (single WebGL
 *     context, see G3's SceneManager),
 *   - when the engine is ready we register `viewport` + `filter` capability
 *     objects on the command host — until then G2's viewport commands stay
 *     `pending` with a visible reason instead of pretending to work,
 *   - the Rhino-style command line (G2 `LineEditor`) is docked bottom-left over
 *     the viewport, exactly as specified in 03 §2.5.
 *
 * Owned by the Lead (integration wave), not by G1/G2/G3.
 */
import { useCallback, type CSSProperties } from "react";
import { Viewport3D } from "../features/viewport";
import type { ViewportEngine } from "../features/viewport/engine/ViewportEngine";
import {
  createViewportHostApi,
  createViewportHostFilterApi,
} from "../features/viewport/hostAdapter";
import { LineEditor } from "../features/line-editor/LineEditor";
import { setCommandHost } from "../commands/host";

/** Viewport region: canvas + HUD + command line overlay. */
export function WorkbenchViewport() {
  const handleReady = useCallback((engine: ViewportEngine | null) => {
    if (!engine) return;
    // Capture this engine instance: the host API closes over it, so commands
    // drive the live renderer instead of a stale one.
    setCommandHost({
      viewport: createViewportHostApi(engine),
      filter: createViewportHostFilterApi(engine),
    });
  }, []);

  return (
    <div
      className="relative flex h-full min-h-0 w-full min-w-0 flex-col"
      data-testid="viewport-host"
      // The command line is docked at the bottom-left of this region; the HUD
      // toolbar must sit above it instead of underneath (W9 / A4 P1-1).
      style={{ "--viewport-line-editor-offset": "30px" } as CSSProperties}
    >
      <div className="relative min-h-0 flex-1">
        <Viewport3D onReady={handleReady} />
      </div>
      <div
        className="pointer-events-auto absolute bottom-1 left-1 z-20 w-[min(560px,calc(100%-0.5rem))]"
        data-testid="line-editor-host"
      >
        <LineEditor />
      </div>
    </div>
  );
}

export default WorkbenchViewport;
