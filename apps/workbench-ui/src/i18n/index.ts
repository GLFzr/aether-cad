/**
 * AETHER-CAD · i18n runtime
 * ============================================================================
 * - `zh-CN` is the default language (`index.html` ships `lang="zh-CN"`).
 * - `en` is the fallback: a key missing from the active locale falls back to
 *   English and, in DEV, logs `console.warn` — it never throws.
 * - Language choice persists in `localStorage` and `<html lang>` is kept in sync.
 * - `t(key, vars)` supports `{placeholder}` substitution.
 * - React consumers subscribe through `useLocale()` / `useT()` so switching the
 *   language re-renders them (`useSyncExternalStore`, no extra dependency).
 *
 * Frozen contract: `Locale` lives in `design/contracts.ts` (one definition only).
 */
import { useCallback, useSyncExternalStore } from "react";
import {
  DEFAULT_LOCALE,
  FALLBACK_LOCALE,
  LOCALES,
  type Locale,
} from "../design/contracts";
import { en } from "./en";
import { zhCN, type MessageDictionary, type MessageKey } from "./zh-CN";

/** localStorage key for the persisted language. */
export const LOCALE_STORAGE_KEY = "aether.locale";

/** Variables that may be interpolated into a message template. */
export type MessageVars = Record<string, string | number>;

const DICTIONARIES: Readonly<Record<Locale, MessageDictionary>> = {
  "zh-CN": zhCN,
  en,
};

const listeners = new Set<() => void>();

function isLocale(value: unknown): value is Locale {
  return typeof value === "string" && (LOCALES as readonly string[]).includes(value);
}

/** Read the persisted locale. Never throws (private mode / disabled storage). */
function readStoredLocale(): Locale {
  try {
    if (typeof window === "undefined") return DEFAULT_LOCALE;
    const stored = window.localStorage.getItem(LOCALE_STORAGE_KEY);
    return isLocale(stored) ? stored : DEFAULT_LOCALE;
  } catch {
    return DEFAULT_LOCALE;
  }
}

let currentLocale: Locale = readStoredLocale();

/** Replace `{name}` placeholders. Unknown placeholders are left intact. */
export function interpolate(template: string, vars?: MessageVars): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (match, name: string) =>
    Object.prototype.hasOwnProperty.call(vars, name) ? String(vars[name]) : match
  );
}

/**
 * Translate one key.
 *
 * Resolution order: active locale → English fallback → the key itself.
 * DEV builds warn for both fallback hits and total misses; production stays
 * silent so a missing translation can never break the workbench.
 */
export function t(key: string, vars?: MessageVars): string {
  const active = DICTIONARIES[currentLocale] as Record<string, string | undefined>;
  const direct = active[key];
  if (direct !== undefined) return interpolate(direct, vars);

  const fallback = (DICTIONARIES[FALLBACK_LOCALE] as Record<string, string | undefined>)[key];
  if (fallback !== undefined) {
    if (import.meta.env.DEV && currentLocale !== FALLBACK_LOCALE) {
      console.warn(`[i18n] missing "${key}" in "${currentLocale}", using "${FALLBACK_LOCALE}"`);
    }
    return interpolate(fallback, vars);
  }

  if (import.meta.env.DEV) {
    console.warn(`[i18n] missing key "${key}" in all locales`);
  }
  return key;
}

/** Translate a typed message key (compile-time checked call sites). */
export function tm(key: MessageKey, vars?: MessageVars): string {
  return t(key, vars);
}

/** Current locale. */
export function getLocale(): Locale {
  return currentLocale;
}

/** Keep `<html lang>` in sync with the active locale. */
function applyDocumentLang(locale: Locale): void {
  if (typeof document === "undefined") return;
  document.documentElement.lang = locale;
}

/**
 * Switch language: persists, updates `<html lang>`, and notifies subscribers.
 * Unknown values are ignored (defensive: storage can be corrupted).
 */
export function setLocale(next: Locale): void {
  if (!isLocale(next) || next === currentLocale) {
    applyDocumentLang(currentLocale);
    return;
  }
  currentLocale = next;
  try {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, next);
  } catch {
    // Language still applies for this session; persistence is best-effort.
  }
  applyDocumentLang(next);
  for (const listener of listeners) listener();
}

/** Subscribe to locale changes (for `useSyncExternalStore`). */
export function subscribeLocale(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/**
 * Initialise the language layer exactly once per document.
 * Safe to call from a React effect or at module import time.
 */
let initialised = false;
export function initI18n(): void {
  if (initialised) {
    applyDocumentLang(currentLocale);
    return;
  }
  initialised = true;
  currentLocale = readStoredLocale();
  applyDocumentLang(currentLocale);
}

/** React hook: current locale, re-rendering on change. */
export function useLocale(): Locale {
  return useSyncExternalStore(subscribeLocale, getLocale, getLocale);
}

/**
 * React hook: stable translator bound to the current locale.
 * The returned function identity changes with the locale so memoised children
 * that depend on it re-render (the translator itself always reads live state).
 */
export function useT(): (key: string, vars?: MessageVars) => string {
  const locale = useLocale();
  return useCallback(
    (key: string, vars?: MessageVars) => {
      // `locale` is intentionally referenced so the callback identity tracks it.
      void locale;
      return t(key, vars);
    },
    [locale]
  );
}

/** Glossary lookup, localised, via the i18n module (single language source). */
export { glossaryText, getGlossaryEntry, GLOSSARY_KEYS } from "./glossary";
export type { GlossaryEntry, GlossaryKey } from "./glossary";
export type { Locale } from "../design/contracts";
export { LOCALES, DEFAULT_LOCALE, FALLBACK_LOCALE } from "../design/contracts";
export type { MessageKey } from "./zh-CN";
