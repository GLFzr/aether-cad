/**
 * AETHER-CAD · feature-local message factory (WP-G6)
 * ============================================================================
 * G0 froze `src/i18n/**`, and WP-G6 must not modify those files. G6 panels
 * therefore ship their own bilingual message tables and mount them on the same
 * runtime contract the global i18n uses:
 *
 *  - `zh-CN` is the source of truth (`as const` → key union),
 *  - `en` is typed as a full mirror, so a missing translation is a type error,
 *  - the active locale comes from G0's `useLocale()` (so switching the language
 *    re-renders), and `{placeholder}` interpolation reuses G0's `interpolate`.
 *
 * The Lead can merge these tables into `i18n/zh-CN.ts` + `en.ts` at integration
 * time without touching panel code (keys are already flat/documented).
 * ============================================================================
 */

import { useCallback } from "react";
import type { Locale } from "../design/contracts";
import { interpolate, useLocale } from "../i18n";

/** Variables interpolated into a feature message template. */
export type FeatureMessageVars = Record<string, string | number>;

/** Translator bound to one feature message table. */
export type FeatureTranslator<Key extends string> = (
  key: Key,
  vars?: FeatureMessageVars
) => string;

/** Return value of {@link createFeatureMessages}. */
export interface FeatureMessages<Key extends string> {
  /** Translate one key for an explicit locale (non-component call sites). */
  readonly messageFor: (key: Key, locale: Locale, vars?: FeatureMessageVars) => string;
  /** Hook: translator for the active locale (re-renders on language switch). */
  readonly useMessages: () => FeatureTranslator<Key>;
  /** All keys (order of the zh table). */
  readonly keys: readonly Key[];
}

/**
 * Build a feature-local message table + `useMessages()` hook.
 *
 * The `en` argument is typed `Record<keyof Zh, string>`: omitting a key is a
 * compile-time error (same guarantee as G0's `en.ts`).
 */
export function createFeatureMessages<Zh extends Record<string, string>>(
  zh: Zh,
  en: Record<keyof Zh, string>
): FeatureMessages<keyof Zh & string> {
  type Key = keyof Zh & string;

  const messageFor = (key: Key, locale: Locale, vars?: FeatureMessageVars): string => {
    const template = locale === "zh-CN" ? zh[key] : en[key];
    return interpolate(template ?? key, vars);
  };

  function useMessages(): FeatureTranslator<Key> {
    const locale = useLocale();
    return useCallback(
      (key: Key, vars?: FeatureMessageVars) => {
        // `locale` is referenced so the callback identity tracks the language.
        void locale;
        return messageFor(key, locale, vars);
      },
      [locale]
    );
  }

  return {
    messageFor,
    useMessages,
    keys: Object.keys(zh) as Key[],
  };
}
