import { FEED_HEADERS, buildAtom, postToFeedItem, spaceOf } from "@/lib/feed";
import { getPublicFeed, getSpaceDomains } from "@/lib/server-api";
import { getPrimaryBlogFeed } from "@/lib/primary-feed";
import { siteName, siteUrl } from "@/lib/site";

export const dynamic = "force-dynamic";

const FEED_LIMIT = 50;

/** Atom 1.0 feed of the platform timeline. It uses the same data as `feed.xml`
 * (RSS 2.0). Both formats exist for compatibility with the different feed readers. */
export async function GET() {
  const primary = await getPrimaryBlogFeed("/atom.xml");
  if (primary) return new Response(buildAtom(primary.meta, primary.items), { headers: FEED_HEADERS.atom });
  const [posts, domains] = await Promise.all([getPublicFeed({ limit: FEED_LIMIT }).catch(() => []), getSpaceDomains()]);
  const xml = buildAtom(
    {
      title: siteName(),
      description: `Ultimi post pubblicati su ${siteName()}.`,
      link: siteUrl(),
      feedUrl: `${siteUrl()}/atom.xml`,
      language: "it",
    },
    posts.map((post) => postToFeedItem(post, spaceOf(post.blog_slug, domains)))
  );
  return new Response(xml, { headers: FEED_HEADERS.atom });
}
