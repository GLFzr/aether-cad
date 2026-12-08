/**
 * AETHER-CAD · import feature barrel (WP-G6)
 *
 * Integration (WP-G7/G1): mount `<ImportWizard />` as the body of the "导入"
 * dialog/panel (File → Import…). It requires the shell's G0 `ToastProvider`.
 * The `onImported` prop is the integration seam: a STEP import activates a new
 * body on the kernel, so the shell should refresh its workspace (e.g.
 * `cadStore.connectBackend()` / `refreshSpatialAnchors()` / re-probe delivery).
 */
export { ImportWizard } from "./ImportWizard";
export type { ImportWizardProps } from "./ImportWizard";
export { detectImportFormat, IMPORT_ACCEPT, importRoutePath } from "./detect";
export type { ImportFormat } from "./detect";
export { summarizeImport } from "./summarize";
export type { ImportSummary, ImportSummaryField, ImportWorkspaceEffect } from "./summarize";
export type { ImportMessageKey } from "./messages";
