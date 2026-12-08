/**
 * Minimal class-name joiner.
 * No dependency (zero new npm packages allowed); falsy entries are dropped.
 */
export type ClassValue = string | number | false | null | undefined;

/** Join class names, ignoring falsy entries. */
export function cn(...values: ClassValue[]): string {
  let out = "";
  for (const value of values) {
    if (!value && value !== 0) continue;
    out = out ? `${out} ${value}` : String(value);
  }
  return out;
}
