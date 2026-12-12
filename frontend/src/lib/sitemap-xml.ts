import type { SitemapEntry } from "./types";

/** Entries per sitemap page. The protocol allows 50,000 (and 50 MB). Far fewer keeps the responses light. */
export const SITEMAP_CHUNK = 5000;

const escapeXml = (s: string): string =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&apos;");

/** Absolute URL of a portal path. `domains` (slug → personal domain, `getSpaceDomains`): the paths of a Space
 * with an active personal domain move there, without the slug. */
export function portalUrl(path: string, siteUrl: string, domains?: Map<string, string>): string {
  const slug = path.split("/")[1]?.split("?")[0] ?? "";
  const domain = slug ? domains?.get(slug) : undefined;
  if (!domain) return siteUrl + path;
  const rest = path.slice(slug.length + 1);
  return `https://${domain}${rest === "" ? "/" : rest}`;
}

/** `<urlset>` with the translations as `xhtml:link rel="alternate" hreflang` (hint for Google and Bing). */
export function urlsetXml(entries: SitemapEntry[], siteUrl: string, domains?: Map<string, string>): string {
  const url = (path: string) => portalUrl(path, siteUrl, domains);
  const urls = entries.map((e) => {
    const alternates = e.alternates
      .map((a) => `    <xhtml:link rel="alternate" hreflang="${escapeXml(a.locale)}" href="${escapeXml(url(a.path))}"/>`)
      .join("\n");
    return [
      "  <url>",
      `    <loc>${escapeXml(url(e.path))}</loc>`,
      e.updated_at ? `    <lastmod>${escapeXml(e.updated_at)}</lastmod>` : "",
      alternates,
      "  </url>",
    ]
      .filter(Boolean)
      .join("\n");
  });
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${urls.join("\n")}\n</urlset>\n`;
}

/** `<sitemapindex>` that points to the pages `/sitemaps/{n}.xml`. */
export function sitemapIndexXml(pages: number, siteUrl: string): string {
  const items = Array.from({ length: pages }, (_, i) => `  <sitemap>\n    <loc>${escapeXml(`${siteUrl}/sitemaps/${i}.xml`)}</loc>\n  </sitemap>`);
  return `<?xml version="1.0" encoding="UTF-8"?>\n<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${items.join("\n")}\n</sitemapindex>\n`;
}

export function xmlResponse(body: string): Response {
  return new Response(body, {
    headers: { "Content-Type": "application/xml; charset=utf-8", "Cache-Control": "public, max-age=0, s-maxage=3600, stale-while-revalidate=86400" },
  });
}
