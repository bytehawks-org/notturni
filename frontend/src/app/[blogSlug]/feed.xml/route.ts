import { notFound } from "next/navigation";

import { FEED_HEADERS, buildRss, postToFeedItem } from "@/lib/feed";
import { getPublicBlog, getPublicBlogPosts } from "@/lib/server-api";
import { articlesOf } from "@/lib/space-mode";
import { spaceAbsoluteUrl } from "@/lib/site";

export const dynamic = "force-dynamic";

interface RouteParams {
  blogSlug: string;
}

/** RSS 2.0 feed of the blog (explicit request). It contains the same published posts shown on its
 * public home (`GET /blogs/{slug}/posts`). Returns `404` if the blog does not exist or is not publicly
 * visible, the same rule as its home. */
export async function GET(_request: Request, { params }: { params: Promise<RouteParams> }) {
  const { blogSlug } = await params;
  const [blog, posts] = await Promise.all([
    getPublicBlog(blogSlug),
    getPublicBlogPosts(blogSlug).catch(() => null),
  ]);
  if (!blog || !posts) notFound();

  const xml = buildRss(
    {
      title: blog.title,
      description: blog.description ?? blog.subtitle ?? `Post pubblicati su ${blog.title}.`,
      link: spaceAbsoluteUrl(blog, `/${blogSlug}`),
      feedUrl: spaceAbsoluteUrl(blog, `/${blogSlug}/feed.xml`),
      language: blog.default_locale,
    },
    articlesOf(blog, posts).map((post) => postToFeedItem(post, blog))
  );
  return new Response(xml, { headers: FEED_HEADERS.rss });
}
