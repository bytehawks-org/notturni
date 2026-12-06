import type { Interest } from "./types";

/** Label of an interest in the current language (block "user interests"):
 * falls back to en, then to the first available translation, then to the
 * canonical key itself if the interest is no longer in the configured list. */
export function interestLabel(interest: Interest | undefined, key: string, locale: string): string {
  if (!interest) return key;
  return interest.translations[locale] ?? interest.translations.en ?? Object.values(interest.translations)[0] ?? key;
}

export function interestsByKey(interests: Interest[]): Map<string, Interest> {
  return new Map(interests.map((i) => [i.key, i]));
}
