import { getPrimaryBlogSlug, getPublicBlog, getSpaceSitemap } from "@/lib/server-api";
import type { SitemapEntry } from "@/lib/types";
import { urlsetXml, xmlResponse } from "@/lib/sitemap-xml";
import { onOwnDomain, siteUrl, spaceHref } from "@/lib/site";

export const dynamic = "force-dynamic";

/** Sitemap of a single Space, at `/{slug}/sitemap.xml` and (rewritten by `proxy.ts`) at `{slug}.{domain}/sitemap.xml`.
 * It lists the canonical addresses: the portal ones, or the Space personal domain when it has an active one. */
export async function GET(_req: Request, { params }: { params: Promise<{ blogSlug: string }> }): Promise<Response> {
  const { blogSlug } = await params;
  const [sitemap, blog, primary] = await Promise.all([getSpaceSitemap(blogSlug), getPublicBlog(blogSlug), getPrimaryBlogSlug()]);
  if (!sitemap) return new Response("Not found", { status: 404 });
  // Sections the owner disabled are not listed: their pages return 404.
  const hidden = new Set<string>();
  if (blog && !blog.public_bibliography_enabled) hidden.add(spaceHref(blogSlug, "/bibliografia", primary));
  if (blog && !blog.public_media_enabled) hidden.add(spaceHref(blogSlug, "/media", primary));
  if (blog && !blog.public_links_enabled) hidden.add(spaceHref(blogSlug, "/link", primary));
  const entries: SitemapEntry[] = sitemap.entries.filter((e) => !hidden.has(e.path));
  // The public map enters the sitemap only if the owner enabled it.
  if (blog?.public_map_enabled) entries.push({ path: spaceHref(blogSlug, "/mappa", primary), updated_at: null, alternates: [] });
  // A Space with an active personal domain lists the addresses on its domain, without the slug
  const domain = blog?.custom_domain;
  if (domain) {
    const own = (path: string) => onOwnDomain(blogSlug, path);
    const moved = entries.map((e) => ({ ...e, path: own(e.path), alternates: e.alternates.map((a) => ({ ...a, path: own(a.path) })) }));
    return xmlResponse(urlsetXml(moved, `https://${domain}`));
  }
  return xmlResponse(urlsetXml(entries, siteUrl()));
}
