/**
 * AETHER-CAD · clipboard helper (WP-G6)
 * ============================================================================
 * Used by the diagnostics centre / import wizard / capability panel to copy a
 * raw kernel payload or an export receipt. Guarded: jsdom has no
 * `navigator.clipboard`, and a failed copy must never throw or claim success.
 * ============================================================================
 */

/** Copy text to the clipboard; returns whether the copy really happened. */
export async function copyTextToClipboard(text: string): Promise<boolean> {
  try {
    const clipboard = typeof navigator !== "undefined" ? navigator.clipboard : undefined;
    if (clipboard && typeof clipboard.writeText === "function") {
      await clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fall through to the legacy selection path.
  }
  try {
    if (typeof document === "undefined") return false;
    const textarea = document.createElement("textarea");
    textarea.value = text;
    textarea.setAttribute("readonly", "true");
    textarea.style.position = "fixed";
    textarea.style.opacity = "0";
    document.body.appendChild(textarea);
    textarea.select();
    const copied =
      typeof document.execCommand === "function" ? (document.execCommand("copy") as boolean) : false;
    textarea.remove();
    return copied;
  } catch {
    return false;
  }
}
