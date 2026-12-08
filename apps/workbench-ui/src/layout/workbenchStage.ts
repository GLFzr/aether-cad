/**
 * AETHER-CAD · Work phases of the shell (WP-G1)
 * ============================================================================
 * IA §4 / 03 §2.1: the command bar is driven by the *phase*, not by the current
 * command (deliberate deviation from SolidWorks' context ribbon):
 *
 *   建模 (model) → 装配 (assemble) → 检查 (inspect) → 交付 (deliver)
 *
 * The phase lives in `uiStore` and is persisted with the layout memory.
 * ============================================================================
 */

/** The four work phases shown in the command bar. */
export type WorkbenchStage = "model" | "assemble" | "inspect" | "deliver";

/** Frozen display order (command bar segmented control + tests). */
export const WORKBENCH_STAGES: readonly WorkbenchStage[] = [
  "model",
  "assemble",
  "inspect",
  "deliver",
] as const;
