/** Common languages offered in the selectors (native language / fallback languages
 * of the profile, see ROADMAP.md). This is not the full ISO 639-1 list. The backend
 * accepts any valid 2-letter code (app/domain/i18n.py). This list has only the most
 * common ones, for a convenient menu. */
export const COMMON_LANGUAGES = [
  "it",
  "en",
  "fr",
  "de",
  "es",
  "pt",
  "nl",
  "pl",
  "ro",
  "sv",
  "el",
  "ru",
  "uk",
  "tr",
  "ar",
  "hi",
  "ja",
  "zh",
  "ko",
];

const displayNamesCache = new Map<string, Intl.DisplayNames>();

/** Name of the language `code` in the UI language `locale` (default: Italian). */
export function languageName(code: string, locale = "it"): string {
  try {
    let displayNames = displayNamesCache.get(locale);
    if (!displayNames) {
      displayNames = new Intl.DisplayNames([locale], { type: "language" });
      displayNamesCache.set(locale, displayNames);
    }
    const name = displayNames.of(code);
    return name ? name.charAt(0).toUpperCase() + name.slice(1) : code;
  } catch {
    return code;
  }
}
