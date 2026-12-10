import { currentBlogLinks } from "@/lib/blog-links";
import { getPublicBlog, getPublicBlogConfig, getPublicPublications } from "@/lib/server-api";
import { hasIntegratedWiki } from "@/lib/space-mode";
import type { Blog, BlogConfig } from "@/lib/types";
import type { BlogLinks } from "@/lib/blog-path";

/** What a public page of a Space needs for its frame: the Space, its palette, the links and the header props.
 * Throws `AccessRequiredError` for a members-only Space and an anonymous caller (the caller shows the gate). */
export async function loadSpacePage(blogSlug: string, current: "posts" | "wiki" = "posts") {
  const [blog, config, links] = await Promise.all([
    getPublicBlog(blogSlug, { gate: true }),
    getPublicBlogConfig(blogSlug),
    currentBlogLinks(blogSlug),
  ]);
  if (!blog) return null;
  const hasPublications = (await getPublicPublications(blogSlug).catch(() => [])).length > 0;
  return {
    blog,
    config,
    links,
    header: {
      blogSlug,
      basePath: links.basePath,
      homeHref: links.homeHref,
      name: blog.title,
      hasMap: blog.public_map_enabled,
      hasWiki: hasIntegratedWiki(blog),
      hasBibliography: blog.public_bibliography_enabled,
      hasMedia: blog.public_media_enabled,
      hasLinks: blog.public_links_enabled,
      hasPublications,
      current: hasIntegratedWiki(blog) ? ("wiki" as const) : current,
    },
  } satisfies { blog: Blog; config: BlogConfig | null; links: BlogLinks; header: object };
}
