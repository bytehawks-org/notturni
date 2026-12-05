/** Generic client-side slug (for example the automatic slug proposal for a post
 * from its title, editor/posts/new): lowercase, accents removed,
 * any sequence of non-alphanumeric characters becomes a hyphen.
 * No minimum length or format rule beyond this. Unlike the blog slug, the backend
 * does not impose a format on the slug of a post. It only checks uniqueness per blog+language and
 * excludes reserved words (permalinks.py). */
export function slugify(text: string, maxLength = 80): string {
  return text
    .toLowerCase()
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, maxLength)
    .replace(/-+$/g, "");
}
