import "server-only";

import { blogLinks, type BlogLinks } from "@/lib/blog-path";
import { getPrimaryBlogSlug } from "@/lib/server-api";

/** `blogLinks` with the primary blog read from the backend (`getPrimaryBlogSlug`). Use it on blog pages. Without the
 * primary blog, `homeHref` of the primary blog in solo mode would not be `/`. */
export async function currentBlogLinks(blogSlug: string): Promise<BlogLinks> {
  return blogLinks(blogSlug, await getPrimaryBlogSlug());
}
