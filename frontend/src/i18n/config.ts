/** UI languages (labels, buttons, messages). Separate from the
 * content language (posts/pages), which has its own locale+slug model
 * on the backend. New language = new file in `src/messages/` + an entry here. */
export const LOCALES = ["it", "en"] as const;
export type Locale = (typeof LOCALES)[number];
/** Last fallback. The app was born in Italian, and the strings not yet
 * migrated to next-intl are Italian. An "en" fallback would mix the languages. */
export const FALLBACK_LOCALE: Locale = "it";
export const LOCALE_COOKIE = "notturni_ui_locale";
export const LOCALE_NAMES: Record<Locale, string> = { it: "Italiano", en: "English" };
export const isLocale = (v: unknown): v is Locale =>
  typeof v === "string" && (LOCALES as readonly string[]).includes(v);
