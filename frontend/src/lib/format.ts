/** Formats dates and numbers in the UI language (next-intl
 * `useLocale()`/`getLocale()`), instead of the various `toLocaleDateString("it-IT")` calls. */
export function formatDate(iso: string, locale: string, opts: Intl.DateTimeFormatOptions = { day: "numeric", month: "long", year: "numeric" }): string {
  return new Date(iso).toLocaleDateString(locale, opts);
}

export function formatDateTime(iso: string, locale: string): string {
  return new Date(iso).toLocaleString(locale, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
}

/** Estimated reading time (≈200 words/min), minimum 1. */
export function readingMinutes(text: string): number {
  const words = text.trim().split(/\s+/).filter(Boolean).length;
  return Math.max(1, Math.round(words / 200));
}
