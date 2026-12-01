/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** "1" enables the deterministic offline mock provider; anything else keeps the UI on the live backend. */
  readonly VITE_USE_MOCK?: string;
  /** Base URL of the AETHER-CAD live kernel server (defaults to http://127.0.0.1:7878). */
  readonly VITE_BACKEND_URL?: string;
}
