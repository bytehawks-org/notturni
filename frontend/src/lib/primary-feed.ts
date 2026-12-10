import { getPublicBlog, getPublicBlogPosts, getPrimaryBlogSlug, getSitemapPage, getSpaceSitemap } from "@/lib/server-api";
import type { SitemapEntry } from "@/lib/types";
import { postToFeedItem, type FeedItem, type FeedMeta } from "@/lib/feed";
import { siteUrl } from "@/lib/site";
import { articlesOf } from "@/lib/space-mode";

/** Primary blog feed for the platform paths `/feed.xml` and `/atom.xml` in solo mode: same content as the
 * home `/`. `null` if not in solo mode, there is no primary blog, or the blog is not visible; the route falls back to the platform
 * feed. */
export async function getPrimaryBlogFeed(
  feedPath: "/feed.xml" | "/atom.xml",
): Promise<{ meta: FeedMeta; items: FeedItem[] } | null> {
  const slug = await getPrimaryBlogSlug();
  if (!slug) return null;
  const [blog, posts] = await Promise.all([getPublicBlog(slug), getPublicBlogPosts(slug).catch(() => null)]);
  if (!blog || !posts) return null;
  return {
    meta: {
      title: blog.title,
      description: blog.description ?? blog.subtitle ?? `Post pubblicati su ${blog.title}.`,
      link: siteUrl(),
      feedUrl: `${siteUrl()}${feedPath}`,
      language: blog.default_locale,
    },
    items: articlesOf(blog, posts).map((post) => postToFeedItem(post)),
  };
}

/** Primary blog paths that the global sitemap does not contain: pages and publications, already at root. */
const PRIMARY_SITEMAP_PREFIXES = ["/pagina/", "/pub/"];

/** Entries `/pagina/..`, `/pub/..` and, if enabled, `/mappa` of the primary blog for the root sitemap (solo mode only). Empty if not in solo mode, there is no
 * primary blog, or its sitemap is not available (404/null). These entries are not in the `total` of the global sitemap. */
export async function getPrimarySitemapExtras(): Promise<SitemapEntry[]> {
  const slug = await getPrimaryBlogSlug();
  if (!slug) return [];
  const space = await getSpaceSitemap(slug);
  if (!space) return [];
  const extras = space.entries.filter((entry) => PRIMARY_SITEMAP_PREFIXES.some((prefix) => entry.path.startsWith(prefix)));
  const blog = await getPublicBlog(slug).catch(() => null);
  // The public links map is listed only when the owner enabled it.
  if (blog?.public_map_enabled) extras.push({ path: "/mappa", updated_at: null, alternates: [] });
  return extras;
}

/** Page `[offset, offset + limit)` of the root sitemap: global entries first, then the primary blog extras.
 * `count` is the virtual total (global + extras), to use for chunking. `null` if the backend does not respond.
 * Beyond the global end the backend responds `total: 0`, so the global total is read from `offset 0`. */
export async function getRootSitemapPage(
  offset: number,
  limit: number,
): Promise<{ count: number; entries: SitemapEntry[] } | null> {
  const [page, extras] = await Promise.all([getSitemapPage(offset, limit), getPrimarySitemapExtras()]);
  if (!page) return null;
  let globalTotal = page.total;
  if (offset > 0 && extras.length > 0) {
    const head = await getSitemapPage(0, 1);
    if (!head) return null;
    globalTotal = head.total;
  }
  const extrasSlice = extras.slice(Math.max(0, offset - globalTotal), Math.max(0, offset + limit - globalTotal));
  return { count: globalTotal + extras.length, entries: [...page.entries, ...extrasSlice] };
}
