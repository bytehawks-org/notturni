import { getCrawlDirectives, getPublicBlog, getSpaceSitemap } from "@/lib/server-api";
import { spaceAbsoluteUrl } from "@/lib/site";

export const dynamic = "force-dynamic";

/** Rewrites the portal paths (`/{slug}/post`) for the Space subdomain, where the prefix is absent. */
function forSubdomain(paths: string[], slug: string): string[] {
  const prefix = `/${slug}`;
  const out = paths
    .filter((p) => p === prefix || p.startsWith(`${prefix}/`))
    .map((p) => (p === prefix ? "/" : p.slice(prefix.length)));
  return Array.from(new Set(out));
}

/** `robots.txt` of `{slug}.{domain}` and of the Space personal domain. It applies the same exclusions as the portal to that Space (search engines and
 * AI crawlers) and points to its sitemap. The path `/{slug}/robots.txt` returns the same response. */
export async function GET(_req: Request, { params }: { params: Promise<{ blogSlug: string }> }): Promise<Response> {
  const { blogSlug } = await params;
  const [directives, sitemap, blog] = await Promise.all([getCrawlDirectives(), getSpaceSitemap(blogSlug), getPublicBlog(blogSlug)]);
  const lines: string[] = [];
  const group = (agent: string, disallow: string[]) => {
    lines.push(`User-agent: ${agent}`, "Allow: /", ...disallow.map((d) => `Disallow: ${d}`), "");
  };
  // Space not indexable (private, excluded, paused…): no sitemap and nothing to crawl
  const search = sitemap ? forSubdomain(directives.search_disallow, blogSlug) : ["/"];
  group("*", search);
  const ai = sitemap ? forSubdomain(directives.ai_disallow, blogSlug) : ["/"];
  if (ai.length > 0) for (const agent of directives.ai_user_agents) group(agent, ai);
  if (sitemap) lines.push(`Sitemap: ${spaceAbsoluteUrl(blog, `/${blogSlug}/sitemap.xml`)}`);
  return new Response(`${lines.join("\n").trim()}\n`, {
    headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "public, max-age=0, s-maxage=3600" },
  });
}
