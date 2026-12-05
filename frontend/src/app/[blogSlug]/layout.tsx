import type { Metadata } from "next";
import type { ReactNode } from "react";

import { spaceIcons, spaceTitleOf } from "@/lib/metadata";
import { getPublicBlog } from "@/lib/server-api";

interface PageParams {
  blogSlug: string;
}

/** Metadata shared by all pages of the Space. The Space title is the fallback (with the platform
 * suffix, never in solo mode). The Space favicon applies to all public pages without repeating it in
 * each one. Without a favicon there is no icon link, and no platform icon link either. Pages set their own
 * absolute title (`spaceTitleOf`): the segment template does not reach the page of the same segment. */
export async function generateMetadata({
  params,
}: {
  params: Promise<PageParams>;
}): Promise<Metadata> {
  const { blogSlug } = await params;
  const blog = await getPublicBlog(blogSlug);
  return {
    title: await spaceTitleOf(blog ? { title: blog.title, subtitle: blog.subtitle } : {}),
    icons: spaceIcons(blog?.favicon_url),
  };
}

export default function BlogLayout({ children }: { children: ReactNode }) {
  return children;
}
