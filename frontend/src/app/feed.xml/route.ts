import { FEED_HEADERS, buildRss, postToFeedItem, spaceOf } from "@/lib/feed";
import { getPublicFeed, getSpaceDomains } from "@/lib/server-api";
import { getPrimaryBlogFeed } from "@/lib/primary-feed";
import { siteName, siteUrl } from "@/lib/site";

// Same as sitemap.ts/robots.ts: without this, Next tries to prerender the
// route at build time and fails if the backend is not reachable.
export const dynamic = "force-dynamic";

const FEED_LIMIT = 50;

/** RSS 2.0 feed of the platform timeline (explicit request). In solo mode with a primary blog, the blog's own feed is served instead. It has the same
 * posts as `GET /api/v1/feed/posts` shown on the home, already filtered by
 * public visibility. See also `atom.xml` for the Atom variant. */
export async function GET() {
  const primary = await getPrimaryBlogFeed("/feed.xml");
  if (primary) return new Response(buildRss(primary.meta, primary.items), { headers: FEED_HEADERS.rss });
  const [posts, domains] = await Promise.all([getPublicFeed({ limit: FEED_LIMIT }).catch(() => []), getSpaceDomains()]);
  const xml = buildRss(
    {
      title: siteName(),
      description: `Ultimi post pubblicati su ${siteName()}.`,
      link: siteUrl(),
      feedUrl: `${siteUrl()}/feed.xml`,
      language: "it",
    },
    posts.map((post) => postToFeedItem(post, spaceOf(post.blog_slug, domains)))
  );
  return new Response(xml, { headers: FEED_HEADERS.rss });
}
