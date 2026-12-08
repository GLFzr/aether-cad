/**
 * AETHER-CAD · file download + size formatting helpers (WP-G6)
 * ============================================================================
 * The workbench is a single-chunk, in-memory SPA (`build.rs` embeds `dist/**`,
 * no URL routing), so deliverables are handed to the browser as a Blob download
 * — the same mechanism the previous UI used (`App.tsx#triggerDownload`).
 *
 * Everything is guarded: jsdom has no `URL.createObjectURL`, so tests exercise
 * the receipt path while the download call returns `false` instead of throwing.
 * ============================================================================
 */

/** Byte length of a UTF-8 text payload. */
export function utf8ByteLength(text: string): number {
  return new TextEncoder().encode(text).byteLength;
}

/** Human byte size: `998 B`, `12.3 kB`, `1.02 MB` (binary-ish, honest units). */
export function formatByteSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} kB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

/**
 * Save a text payload with the browser's download flow.
 *
 * Returns `true` when a download was initiated and `false` when the runtime has
 * no object-URL support (jsdom/tests) — the caller still shows the receipt, so a
 * missing download can never masquerade as a missing export.
 */
export function saveTextFile(filename: string, content: string, mimeType: string): boolean {
  try {
    if (typeof document === "undefined" || typeof Blob === "undefined") return false;
    if (typeof URL === "undefined" || typeof URL.createObjectURL !== "function") return false;
    const blob = new Blob([content], { type: mimeType });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = filename;
    anchor.rel = "noopener";
    anchor.style.display = "none";
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 0);
    return true;
  } catch {
    return false;
  }
}
