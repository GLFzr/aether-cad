/**
 * AETHER-CAD · File transfer + clipboard helpers (WP-G2)
 * ============================================================================
 * Thin, honest wrappers around the browser primitives the command layer needs:
 *
 *  - `downloadText` — `⌘S` / export results. Uses an object URL when available
 *    and falls back to a data URL, so jsdom and hardened webviews still behave
 *    (a missing capability throws a typed error instead of a silent no-op).
 *  - `copyText` — real `navigator.clipboard` write; when the API is missing or
 *    the write is denied the caller falls back to *showing the text*, never to
 *    "copied!" without evidence.
 *  - `byteSize` — honest size reporting for export receipts.
 */

/** True when the environment can construct a Blob. */
export function canBlob(): boolean {
  return typeof Blob !== "undefined";
}

/** Honest byte length of a UTF-8 string (falls back to code-unit count). */
export function byteSize(text: string): number {
  if (!canBlob()) return text.length;
  try {
    return new Blob([text]).size;
  } catch {
    return text.length;
  }
}

/** Typed failure for environments without download support. */
export class TransferUnavailableError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "TransferUnavailableError";
  }
}

/**
 * Download `content` as `filename`. Returns the byte size written.
 * Throws {@link TransferUnavailableError} when the DOM cannot host an anchor.
 */
export function downloadText(
  filename: string,
  content: string,
  mimeType = "text/plain;charset=utf-8"
): number {
  if (typeof document === "undefined" || !canBlob()) {
    throw new TransferUnavailableError("This environment cannot create files.");
  }
  const blob = new Blob([content], { type: mimeType });
  let objectUrl: string | null = null;
  let href: string;
  if (typeof URL !== "undefined" && typeof URL.createObjectURL === "function") {
    objectUrl = URL.createObjectURL(blob);
    href = objectUrl;
  } else {
    href = `data:${mimeType},${encodeURIComponent(content)}`;
  }
  const anchor = document.createElement("a");
  anchor.href = href;
  anchor.download = filename;
  anchor.rel = "noopener";
  anchor.style.display = "none";
  document.body.appendChild(anchor);
  try {
    anchor.click();
  } finally {
    anchor.remove();
    if (objectUrl && typeof URL.revokeObjectURL === "function") {
      URL.revokeObjectURL(objectUrl);
    }
  }
  return blob.size;
}

/** Result of a clipboard attempt. */
export interface ClipboardResult {
  readonly copied: boolean;
  /** Localized/raw error when the write failed. */
  readonly error?: string;
}

/**
 * Write text to the system clipboard.
 * The caller MUST handle `copied === false` by surfacing the text itself.
 */
export async function copyText(text: string): Promise<ClipboardResult> {
  const clipboard = typeof navigator === "undefined" ? undefined : navigator.clipboard;
  if (!clipboard || typeof clipboard.writeText !== "function") {
    return { copied: false, error: "navigator.clipboard is unavailable" };
  }
  try {
    await clipboard.writeText(text);
    return { copied: true };
  } catch (error) {
    return { copied: false, error: error instanceof Error ? error.message : String(error) };
  }
}
