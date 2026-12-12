import type { Metadata, ResolvingMetadata } from "next";
import { permanentRedirect } from "next/navigation";

import { BlogHome, blogHomeMetadata } from "@/components/blog/BlogHome";
import { isOnBlogSubdomain } from "@/lib/blog-path";
import { getPrimaryBlogSlug } from "@/lib/server-api";
import { isPrimaryBlog } from "@/lib/site";

interface PageParams {
  blogSlug: string;
}

export async function generateMetadata({ params }: { params: Promise<PageParams> }, parent: ResolvingMetadata): Promise<Metadata> {
  const { blogSlug } = await params;
  return blogHomeMetadata({ blogSlug }, parent);
}

/** Blog home at `/{blogSlug}`. In solo mode the primary blog home is at `/`. Here the exact path
 * `/{primarySlug}` redirects to `/` (subpages stay at `/{primarySlug}/...`). On a subdomain the proxy
 * rewrites `/` to `/{slug}`, so no redirect happens there, otherwise it would loop. */
export default async function BlogHomePage({
  params,
  searchParams,
}: {
  params: Promise<PageParams>;
  searchParams: Promise<{ category?: string; layout_preview?: string }>;
}) {
  const [{ blogSlug }, { category, layout_preview: preview }] = await Promise.all([params, searchParams]);
  if (isPrimaryBlog(blogSlug, await getPrimaryBlogSlug()) && !(await isOnBlogSubdomain(blogSlug))) {
    permanentRedirect(category ? `/?category=${encodeURIComponent(category)}` : "/");
  }
  return <BlogHome blogSlug={blogSlug} category={category} preview={preview} />;
}
