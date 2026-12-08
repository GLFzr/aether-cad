/**
 * AETHER-CAD · WP-G4 · CodeEditorSlotPanel
 * ============================================================================
 * Slot-ready wrapper for the frozen G1 panel registry. Mounts
 * {@link CodeEditorPanel} bare (`chrome={false}`) so the dock keeps exactly one
 * title row (03 §1.5). Prefer registering it in the **left** dock next to the
 * feature tree (G1 renders two left panels as G0 `Tabs`) or in the right dock.
 *
 * ```ts
 * useEffect(() => registerPanel("left", {
 *   id: "editor.source",
 *   titleKey: "editor.title",
 *   icon: "Braces",
 *   component: CodeEditorSlotPanel,
 *   order: 20,
 * }), []);
 * ```
 */
import { CodeEditorPanel } from "./CodeEditorPanel";

/** Bare-body source editor for a G1 dock. */
export function CodeEditorSlotPanel() {
  return <CodeEditorPanel chrome={false} />;
}
