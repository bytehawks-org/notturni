import { SITEMAP_CHUNK, sitemapIndexXml, urlsetXml, xmlResponse } from "@/lib/sitemap-xml";
import { getRootSitemapPage } from "@/lib/primary-feed";
import { getSpaceDomains } from "@/lib/server-api";
import { siteUrl } from "@/lib/site";

// Same as robots.txt: without this, Next tries to prerender the route at build time and fails if the backend
// is not reachable. At runtime it is still cached by the fetch window.
export const dynamic = "force-dynamic";

/** Global sitemap: a single `<urlset>` while it fits on one page, then an index pointing to `/sitemaps/{n}.xml`.
 * In solo mode it also includes the pages and publications of the primary blog, at root URLs (see `getRootSitemapPage`).
 * A portal closed to indexing (`noindex`) returns an empty list. */
export async function GET(): Promise<Response> {
  const page = await getRootSitemapPage(0, SITEMAP_CHUNK);
  if (!page) return new Response("Sitemap non disponibile", { status: 503 });
  if (page.count > SITEMAP_CHUNK) return xmlResponse(sitemapIndexXml(Math.ceil(page.count / SITEMAP_CHUNK), siteUrl()));
  return xmlResponse(urlsetXml(page.entries, siteUrl(), await getSpaceDomains()));
}
