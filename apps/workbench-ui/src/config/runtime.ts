/**
 * Runtime configuration for the AETHER-CAD workbench.
 *
 * The offline mock provider is *opt-in*: it is only used when the build/dev
 * environment explicitly sets `VITE_USE_MOCK=1`. Every other build talks to the
 * live kernel server over HTTP (`crates/aether-app/src/server.rs`).
 */

/** Default endpoint of the Rust live kernel server. */
export const DEFAULT_BACKEND_URL = "http://127.0.0.1:7878";

/** True only when the environment explicitly asks for the offline mock provider. */
export function isMockModeEnabled(flag: unknown = import.meta.env.VITE_USE_MOCK): boolean {
  return flag === "1" || flag === 1 || flag === true;
}

/** Resolved backend base URL (no trailing slash). */
export function resolveBackendUrl(raw: unknown = import.meta.env.VITE_BACKEND_URL): string {
  const value = typeof raw === "string" && raw.trim().length > 0 ? raw.trim() : DEFAULT_BACKEND_URL;
  return value.replace(/\/+$/, "");
}

/** Snapshot of the environment for the currently loaded bundle. */
export const IS_MOCK_MODE: boolean = isMockModeEnabled();
export const BACKEND_URL: string = resolveBackendUrl();
