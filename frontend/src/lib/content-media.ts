/** Content warning categories, Bluesky style (CLAUDE.md #3). Same
 * vocabulary as crates/noct-posts/src/rules.rs.
 * They travel in the Markdown `title` of images embedded in the content
 * (`![alt](url "sensitive:nudity,explicit")`, see frontend/src/lib/markdown.ts
 * for the blurred/clickable rendering on the public page), or in a
 * dedicated field (`cover_image_categories`) for the cover image, which is not
 * part of the Markdown content. */
export const SENSITIVITY_CATEGORIES = ["suggestive", "nudity", "explicit", "other"] as const;

export type SensitivityCategory = (typeof SENSITIVITY_CATEGORIES)[number];

/** Groups shown in the content warning modal. The heading and the category
 * labels are catalog keys in the `SensitivityCategories` namespace: resolve
 * them in the component, never hard-code text here. */
export const SENSITIVITY_CATEGORY_GROUPS: { headingKey: "groupAdult" | "groupOther"; categories: SensitivityCategory[] }[] = [
  { headingKey: "groupAdult", categories: ["suggestive", "nudity", "explicit"] },
  { headingKey: "groupOther", categories: ["other"] },
];

/** Extracts the categories from a Markdown `title` (`"sensitive"` or
 * `"sensitive:cat1,cat2"`). Same parsing as
 * crates/noct-posts/src/rules.rs. */
export function parseSensitivityCategories(title: string | null | undefined): SensitivityCategory[] {
  if (!title || !title.startsWith("sensitive")) return [];
  const raw = title.slice("sensitive".length).replace(/^:/, "");
  if (!raw) return [];
  return raw
    .split(",")
    .map((c) => c.trim())
    .filter((c): c is SensitivityCategory => (SENSITIVITY_CATEGORIES as readonly string[]).includes(c));
}

export function isFlaggedSensitive(title: string | null | undefined): boolean {
  return !!title && title.startsWith("sensitive");
}

/** Builds the Markdown `title` to attach to the image, from the
 * categories chosen in the modal. `"sensitive"` alone if no specific
 * category was given (same as the automatic flag only). `undefined` if the list is empty AND
 * nothing should be flagged any more: handled by the caller, not by this function. */
export function buildSensitiveTitle(categories: SensitivityCategory[]): string {
  return categories.length > 0 ? `sensitive:${categories.join(",")}` : "sensitive";
}

/** An image is sensitive if flagged by automoderation (`is_sensitive`) or by the author (categories chosen). */
export function isMediaSensitive(media: { is_sensitive: boolean; categories: readonly string[] }): boolean {
  return media.is_sensitive || media.categories.length > 0;
}
