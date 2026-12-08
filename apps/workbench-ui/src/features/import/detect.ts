/**
 * AETHER-CAD · import format detection (WP-G6)
 * ============================================================================
 * The wizard picks the kernel endpoint from the file extension. There are three
 * import routes (05 report §2.2 entries 10-12):
 *   - STEP  → `/api/import/stp`  (alias `/step`) — real B-Rep (OCCT build);
 *   - DXF   → `/api/import/dxf`  — sketch profile summary only;
 *   - IGES  → `/api/import/igs`  (alias `/iges`) — curve/profile summary only.
 * An unknown extension is rejected locally with an explicit message instead of
 * sending bytes to a guessed endpoint.
 * ============================================================================
 */

/** Kernel import formats reachable from the workbench. */
export type ImportFormat = "step" | "dxf" | "iges";

/** `accept` attribute of the file input (only real endpoints). */
export const IMPORT_ACCEPT = ".stp,.step,.igs,.iges,.dxf";

/** Extension → format map (lower-case, dot included). */
const EXTENSION_FORMAT: Readonly<Record<string, ImportFormat>> = {
  ".stp": "step",
  ".step": "step",
  ".dxf": "dxf",
  ".igs": "iges",
  ".iges": "iges",
};

/** Resolve the import format from a filename; `null` when unsupported. */
export function detectImportFormat(fileName: string): ImportFormat | null {
  const normalized = fileName.trim().toLowerCase();
  const dot = normalized.lastIndexOf(".");
  if (dot < 0) return null;
  return EXTENSION_FORMAT[normalized.slice(dot)] ?? null;
}

/** Short technical label of the kernel route used for a format. */
export function importRoutePath(format: ImportFormat): string {
  switch (format) {
    case "step":
      return "/api/import/stp";
    case "dxf":
      return "/api/import/dxf";
    case "iges":
      return "/api/import/igs";
  }
}
