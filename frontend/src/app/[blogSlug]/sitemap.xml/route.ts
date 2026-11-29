import { getPrimaryBlogSlug, getPublicBlog, getSpaceSitemap } from "@/lib/server-api";
import type { SitemapEntry } from "@/lib/types";
import { urlsetXml, xmlResponse } from "@/lib/sitemap-xml";
import { siteUrl, spaceHref } from "@/lib/site";

export const dynamic = "force-dynamic";

/** Sitemap di un solo Spazio, su `/{slug}/sitemap.xml` e (riscritta da `proxy.ts`) su `{slug}.{dominio}/sitemap.xml`.
 * Elenca gli indirizzi canonici del portale, perché sono quelli che i motori di ricerca indicizzano. */
export async function GET(_req: Request, { params }: { params: Promise<{ blogSlug: string }> }): Promise<Response> {
  const { blogSlug } = await params;
  const [sitemap, blog, primary] = await Promise.all([getSpaceSitemap(blogSlug), getPublicBlog(blogSlug), getPrimaryBlogSlug()]);
  if (!sitemap) return new Response("Not found", { status: 404 });
  const entries: SitemapEntry[] = [...sitemap.entries];
  // La mappa pubblica entra in sitemap solo se il proprietario l'ha abilitata.
  if (blog?.public_map_enabled) entries.push({ path: spaceHref(blogSlug, "/mappa", primary), updated_at: null, alternates: [] });
  return xmlResponse(urlsetXml(entries, siteUrl()));
}
