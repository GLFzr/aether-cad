/**
 * AETHER-CAD · Shared SceneManager host (WP-G3)
 * ============================================================================
 * Exactly one WebGL context exists per document, no matter how the React tree
 * mounts/unmounts the viewport. Components acquire the shared manager and
 * release it on unmount; the manager is disposed when the last consumer leaves.
 *
 * The renderer factory is wrapped here (not inside `SceneManager`) so the
 * acceptance probe can count **actual renderer creations** independently of
 * anything the engine does.
 * ============================================================================
 */

import type { ThemeName } from "../../../design/tokens";
import { SceneManager } from "./SceneManager";
import { createDefaultRendererFactory, type FrameScheduler, type RendererFactory } from "./types";

/** Options accepted when acquiring the shared manager. */
export interface SharedSceneManagerOptions {
  readonly container: HTMLElement;
  readonly rendererFactory?: RendererFactory;
  readonly scheduler?: FrameScheduler;
  readonly theme?: ThemeName;
}

let sharedManager: SceneManager | null = null;
let references = 0;
let rendererFactoryCalls = 0;

/** Total renderer constructions since module load (acceptance counter). */
export function getSharedRendererFactoryCalls(): number {
  return rendererFactoryCalls;
}

/**
 * Acquire the process-wide scene manager.
 *
 * Reuses the existing instance (and therefore the existing WebGL context) when
 * one is alive; the renderer factory is only invoked on a cold acquire.
 */
export function acquireSharedSceneManager(options: SharedSceneManagerOptions): SceneManager {
  references += 1;
  if (sharedManager && !sharedManager.isDisposed) {
    if (options.container) sharedManager.attach(options.container);
    return sharedManager;
  }
  const baseFactory = options.rendererFactory ?? createDefaultRendererFactory;
  const countingFactory: RendererFactory = () => {
    rendererFactoryCalls += 1;
    return baseFactory();
  };
  sharedManager = new SceneManager({
    container: options.container,
    rendererFactory: countingFactory,
    scheduler: options.scheduler,
    theme: options.theme,
  });
  return sharedManager;
}

/** Release the shared manager; disposes it when the last consumer leaves. */
export function releaseSharedSceneManager(manager: SceneManager): void {
  if (sharedManager !== manager) return;
  references = Math.max(0, references - 1);
  if (references > 0) return;
  sharedManager.dispose();
  sharedManager = null;
}

/** Current shared instance (null when nothing is mounted). */
export function getSharedSceneManager(): SceneManager | null {
  return sharedManager;
}

/**
 * Force-release the shared manager (test isolation only).
 * Production code uses acquire/release; this exists so one test cannot leak a
 * fake renderer into the next one.
 */
export function resetSharedSceneManagerForTests(): void {
  sharedManager?.dispose();
  sharedManager = null;
  references = 0;
  rendererFactoryCalls = 0;
}
