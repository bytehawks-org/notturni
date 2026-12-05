/** Revalidation of the cache of public Server Components.
 *
 * The public fetches in `server-api.ts` (feed, post, blog, bibliographies, pages)
 * are cached with a time window (`REVALIDATE_SECONDS`) and with a
 * set of tags. This lets the backend invalidate them in a targeted way after a
 * change (publish/update of a post, config or settings of a blog,
 * static pages). See the route handler `app/api/revalidate`.
 *
 * The tag strings must stay identical to those used by the backend in
 * `crates/noct-core/src/revalidate.rs`. Changing them in one place breaks
 * the invalidation without visible errors.
 */

/** Time-based revalidation window (seconds). Even without the backend
 * webhook, an edited public content becomes consistent again within this
 * interval. */
export const REVALIDATE_SECONDS = 60;

export const revalidateTags = {
  /** Homepage: chronological feed + trends. */
  feed: (): string => "feed",
  /** All public pages of a blog (posts, bibliographies, blog detail). */
  blog: (slug: string): string => `blog:${slug}`,
  /** Public page of a single post (permalink). */
  post: (blogSlug: string, postSlug: string): string => `post:${blogSlug}:${postSlug}`,
  /** List of the platform static pages. */
  platformPages: (): string => "platform-pages",
  /** A single platform static page (`/p/{slug}`). */
  platformPage: (slug: string): string => `platform-page:${slug}`,
  /** A single static page of a blog (`/{blog}/pagina/{slug}`). */
  blogPage: (blogSlug: string, pageSlug: string): string => `blog-page:${blogSlug}:${pageSlug}`,
  /** Public page of a user (`/u/{username}`): profile, followers, blog, comments. */
  user: (username: string): string => `user:${username}`,
  /** Platform footer (columns 1-3 + bottom bar): one shared tag,
   * not per blog. It is shown on every public page. */
  platformFooter: (): string => "platform-footer",
  /** UI texts changed by the administrators (`/admin/testi`). */
  siteTexts: (): string => "site-texts",
  /** Portal identity and meta tags (`/admin/seo`). */
  siteSeo: (): string => "site-seo",
} as const;
