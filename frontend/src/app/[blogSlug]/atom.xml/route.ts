import { notFound } from "next/navigation";

import { FEED_HEADERS, buildAtom, postToFeedItem } from "@/lib/feed";
import { getPublicBlog, getPublicBlogPosts } from "@/lib/server-api";
import { articlesOf } from "@/lib/space-mode";
import { spaceAbsoluteUrl } from "@/lib/site";

export const dynamic = "force-dynamic";

interface RouteParams {
  blogSlug: string;
}

/** Atom 1.0 feed of the blog. It uses the same data as `feed.xml` (RSS 2.0) for this blog. */
export async function GET(_request: Request, { params }: { params: Promise<RouteParams> }) {
  const { blogSlug } = await params;
  const [blog, posts] = await Promise.all([
    getPublicBlog(blogSlug),
    getPublicBlogPosts(blogSlug).catch(() => null),
  ]);
  if (!blog || !posts) notFound();

  const xml = buildAtom(
    {
      title: blog.title,
      description: blog.description ?? blog.subtitle ?? `Post pubblicati su ${blog.title}.`,
      link: spaceAbsoluteUrl(blog, `/${blogSlug}`),
      feedUrl: spaceAbsoluteUrl(blog, `/${blogSlug}/atom.xml`),
      language: blog.default_locale,
    },
    articlesOf(blog, posts).map((post) => postToFeedItem(post, blog))
  );
  return new Response(xml, { headers: FEED_HEADERS.atom });
}
