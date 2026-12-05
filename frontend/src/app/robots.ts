import type { MetadataRoute } from "next";

import { getCrawlDirectives, getSiteSeo } from "@/lib/server-api";
import { siteUrl } from "@/lib/site";

// Without this, Next tries to prerender /robots.txt at build time (special routes are
// "cached by default", see the Next.js docs). The build then fails if the backend is not reachable at that moment.
// At runtime the response is still cached by the REVALIDATE_SECONDS window of the
// fetch in getCrawlDirectives, not here.
export const dynamic = "force-dynamic";

/** Dynamically generated robots.txt (point 6: opt-in for crawlers at blog/post level,
 * see crates/noct-posts/src/seo.rs). A specific user-agent group fully replaces `User-agent: *` for that bot.
 * It does not merge with it. So `ai_disallow` is already a superset of `search_disallow` (see the
 * comment in build_crawl_directives). There is no need to merge them here. */
export default async function robots(): Promise<MetadataRoute.Robots> {
  // Portal closed to indexing (`/admin/seo`): no crawler is allowed, and there is nothing to report
  if ((await getSiteSeo("it"))?.noindex) return { rules: [{ userAgent: "*", disallow: "/" }] };
  const { search_disallow, ai_disallow, ai_user_agents } = await getCrawlDirectives();

  const rules: MetadataRoute.Robots["rules"] = [
    { userAgent: "*", allow: "/", disallow: search_disallow.length > 0 ? search_disallow : undefined },
  ];

  if (ai_disallow.length > 0) {
    for (const userAgent of ai_user_agents) {
      rules.push({ userAgent, allow: "/", disallow: ai_disallow });
    }
  }

  return { rules, sitemap: `${siteUrl()}/sitemap.xml` };
}
