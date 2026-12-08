/**
 * AETHER-CAD · Bilingual text for feature panels (WP-G5)
 * ============================================================================
 * The design system ships one i18n dictionary (`src/i18n/**`, WP-G0) that is
 * frozen for the duration of the GUI rewrite: feature work packages may read
 * `t()` / `useT()` but may not add keys. G5 therefore keeps its own strings
 * inline as `(zh-CN, en)` pairs and resolves them through the SAME locale
 * runtime, so:
 *   - zh-CN is the default (plan D-051),
 *   - switching language re-renders the panel (`useLocale` subscription),
 *   - no second locale store is introduced.
 *
 * Once G0's dictionary is opened for extension again, the inline pairs can be
 * lifted into `src/i18n/zh-CN.ts` / `en.ts` one-to-one (see WP-G5 REPORT §9).
 */
import { useCallback } from "react";
import { getLocale, useLocale } from "../i18n";

/** Values substituted into `{name}` placeholders. */
export type UiTextVars = Record<string, string | number>;

/** Replace `{name}` placeholders; unknown ones are left intact (never throw). */
export function interpolateUiText(template: string, vars?: UiTextVars): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (match, name: string) =>
    Object.prototype.hasOwnProperty.call(vars, name) ? String(vars[name]) : match
  );
}

/**
 * Resolve one inline pair against the CURRENT locale (non-reactive).
 * Use {@link useUiText} inside components so a language switch re-renders.
 */
export function uiText(zh: string, en: string, vars?: UiTextVars): string {
  return interpolateUiText(getLocale() === "en" ? en : zh, vars);
}

/**
 * React hook returning `text(zh, en, vars)` bound to the active locale.
 * The function identity changes with the locale, matching `useT()`.
 */
export function useUiText(): (zh: string, en: string, vars?: UiTextVars) => string {
  const locale = useLocale();
  return useCallback(
    (zh: string, en: string, vars?: UiTextVars) =>
      interpolateUiText(locale === "en" ? en : zh, vars),
    [locale]
  );
}
