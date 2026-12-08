/**
 * AETHER-CAD · Theme provider
 * ============================================================================
 * Owns the light/dark/system preference and applies it to the document:
 *   - `<html data-theme="light|dark">`  → token switch (styles/tokens.css)
 *   - `<html data-theme-mode="…">`      → what the user picked (for menus/tests)
 *   - `<html class="dark">`             → keeps Tailwind `dark:` utilities usable
 *   - `color-scheme`                    → comes from tokens.css per theme
 *
 * The preference is persisted in localStorage and `system` follows
 * `prefers-color-scheme` live (add/remove listener; jsdom-safe guards).
 *
 * Frozen contract: `ThemeMode` / `ResolvedTheme` come from design/contracts.ts.
 */
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import type { ResolvedTheme, ThemeMode } from "./contracts";
import { THEME_MODES } from "./contracts";

/** localStorage key for the theme preference. */
export const THEME_STORAGE_KEY = "aether.theme";

/** `prefers-color-scheme: dark` probe (guarded: jsdom has no matchMedia). */
export function systemPrefersDark(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return false;
  }
  try {
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  } catch {
    return false;
  }
}

/** Resolve a stored mode into the theme that is actually painted. */
export function resolveTheme(mode: ThemeMode): ResolvedTheme {
  if (mode === "system") return systemPrefersDark() ? "dark" : "light";
  return mode;
}

function isThemeMode(value: unknown): value is ThemeMode {
  return typeof value === "string" && (THEME_MODES as readonly string[]).includes(value);
}

/**
 * Explicit one-shot theme override from the URL (`?theme=light|dark|system`).
 *
 * Acceptance screenshots and embedding hosts need to force a theme without
 * touching localStorage (the packaged app's offline UI is also screenshotted in
 * both themes). The override is read once at boot and never persisted, so a
 * normal user preference still wins on the next launch.
 */
export function readUrlThemeModeOverride(): ThemeMode | null {
  try {
    if (typeof window === "undefined") return null;
    const value = new URLSearchParams(window.location.search).get("theme");
    return isThemeMode(value) ? value : null;
  } catch {
    return null;
  }
}

/** Read the persisted mode; falls back to `system` (matches macOS defaults). */
export function readStoredThemeMode(storageKey: string = THEME_STORAGE_KEY): ThemeMode {
  try {
    if (typeof window === "undefined") return "system";
    const stored = window.localStorage.getItem(storageKey);
    return isThemeMode(stored) ? stored : "system";
  } catch {
    return "system";
  }
}

/**
 * Paint a resolved theme onto the document.
 * Idempotent; safe to call before React renders (used to avoid a theme flash).
 */
export function applyResolvedTheme(
  resolved: ResolvedTheme,
  mode: ThemeMode = resolved
): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  root.dataset.theme = resolved;
  root.dataset.themeMode = mode;
  root.classList.toggle("dark", resolved === "dark");
}

/** Public theme API consumed by layout / menus / settings. */
export interface ThemeContextValue {
  /** What the user selected. */
  readonly mode: ThemeMode;
  /** The theme currently painted. */
  readonly resolved: ResolvedTheme;
  readonly setMode: (mode: ThemeMode) => void;
  /** Flip between light and dark (system resolves first). */
  readonly toggle: () => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

export interface ThemeProviderProps {
  readonly children: ReactNode;
  /** Overrides the persisted preference (useful for tests / demos). */
  readonly defaultMode?: ThemeMode;
  /** localStorage key override (tests use an isolated key). */
  readonly storageKey?: string;
}

/**
 * Provides theme state and applies it to `<html>`.
 *
 * The first render is synchronous (state initializer) so the very first paint
 * already carries the persisted theme instead of flashing the light default.
 */
export function ThemeProvider({
  children,
  defaultMode,
  storageKey = THEME_STORAGE_KEY,
}: ThemeProviderProps) {
  const [mode, setModeState] = useState<ThemeMode>(() => {
    const initial = defaultMode ?? readUrlThemeModeOverride() ?? readStoredThemeMode(storageKey);
    applyResolvedTheme(resolveTheme(initial), initial);
    return initial;
  });

  const [resolved, setResolved] = useState<ResolvedTheme>(() => resolveTheme(mode));

  const setMode = useCallback(
    (next: ThemeMode) => {
      if (!isThemeMode(next)) return;
      setModeState(next);
      try {
        window.localStorage.setItem(storageKey, next);
      } catch {
        // Persistence is best-effort: the session still switches.
      }
    },
    [storageKey]
  );

  // System preference tracking (only meaningful in "system" mode).
  useEffect(() => {
    if (mode !== "system") return;
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;

    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => setResolved(media.matches ? "dark" : "light");
    setResolved(media.matches ? "dark" : "light");

    if (typeof media.addEventListener === "function") {
      media.addEventListener("change", onChange);
      return () => media.removeEventListener("change", onChange);
    }
    // Safari < 14 fallback.
    media.addListener(onChange);
    return () => media.removeListener(onChange);
  }, [mode]);

  // Explicit modes set the resolution directly.
  useEffect(() => {
    if (mode === "system") return;
    setResolved(mode);
  }, [mode]);

  // Apply + persist on every resolved change.
  useEffect(() => {
    applyResolvedTheme(resolved, mode);
    try {
      window.localStorage.setItem(storageKey, mode);
    } catch {
      // ignore
    }
  }, [resolved, mode, storageKey]);

  const toggle = useCallback(() => {
    setMode(resolveTheme(mode) === "dark" ? "light" : "dark");
  }, [mode, setMode]);

  const value = useMemo<ThemeContextValue>(
    () => ({ mode, resolved, setMode, toggle }),
    [mode, resolved, setMode, toggle]
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

/**
 * Access the theme. Throws when used outside `ThemeProvider` — a silent default
 * would let a component render with the wrong theme and hide the bug.
 */
export function useTheme(): ThemeContextValue {
  const value = useContext(ThemeContext);
  if (!value) {
    throw new Error("useTheme must be used inside <ThemeProvider>");
  }
  return value;
}
