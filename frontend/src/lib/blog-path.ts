import { headers } from "next/headers";
import { isPrimaryBlog, siteHost, subdomainsEnabled } from "@/lib/site";
import { SPACE_DOMAIN_HEADER } from "@/lib/space-domain";

export interface BlogLinks {
  /** Prefix to prepend to internal links *built by hand* (for example
   * `${basePath}/media`): `/{blogSlug}` when the page is reached
   * path-based (`notturni.eu/{blogSlug}/...`, always true until the DNS
   * wildcard is configured), empty string when it is reached from its
   * own subdomain (`{blogSlug}.notturni.eu/...`). `src/proxy.ts`
   * has already rewritten the path internally by adding the slug. Repeating it
   * in the href would produce a double segment. The primary blog in solo mode
   * is at the root of the main domain: `basePath` is also an empty string
   * path-based (see `homeHref`). */
  basePath: string;
  /** Href of the blog home. `/` for the primary blog in solo mode (also
   * path-based) and on the subdomain; otherwise `/{blogSlug}`. */
  homeHref: string;
  /** Converts an absolute permalink already prefixed with the slug (for example
   * `Post.permalink`, `/{blogSlug}/{postSlug}`, computed by the backend, see
   * crates/noct-posts) into the correct href for the current context. Unchanged
   * for `/post/...` permalinks. On the subdomain, and for the primary blog in
   * solo mode, the slug is removed from the start. Otherwise it stays unchanged. Always
   * use it for hrefs that already arrive formatted from the API. Never concatenate
   * them by hand as `${basePath}${permalink}`. */
  fromPermalink: (permalink: string) => string;
}

/** `true` if the request comes from the blog's own host: its subdomain (`{blogSlug}.{host}`) or its personal
 * domain (`proxy.ts` rewrote it and set `SPACE_DOMAIN_HEADER`). Links are then built without the slug. */
export async function isOnBlogSubdomain(blogSlug: string): Promise<boolean> {
  const h = await headers();
  if (h.get(SPACE_DOMAIN_HEADER)) return true;
  const hostname = (h.get("host") ?? "").split(":")[0];
  return subdomainsEnabled() && hostname === `${blogSlug}.${siteHost()}`;
}

/** `primarySlug`: slug of the primary blog (`getPrimaryBlogSlug()`), or `null`/omitted. For the primary blog in solo mode,
 * `basePath` is `""` (root of the main domain) and `homeHref` is `/`. The `/post/...` permalinks stay unchanged.
 * Pages use `currentBlogLinks` (`@/lib/blog-links`), which reads the primary blog from the backend. */
export async function blogLinks(blogSlug: string, primarySlug?: string | null): Promise<BlogLinks> {
  const onSubdomain = await isOnBlogSubdomain(blogSlug);
  const primary = isPrimaryBlog(blogSlug, primarySlug);
  const prefix = `/${blogSlug}`;
  const rootAware = onSubdomain || primary;
  return {
    basePath: rootAware ? "" : prefix,
    homeHref: rootAware ? "/" : prefix,
    fromPermalink: (permalink) =>
      rootAware && !permalink.startsWith("/post/") && permalink.startsWith(`${prefix}/`)
        ? permalink.slice(prefix.length)
        : permalink,
  };
}

/** Only the prefix (pages without permalinks to rewrite). Shortcut over
 * `blogLinks` for the callers that do not need it. */
export async function blogBasePath(blogSlug: string): Promise<string> {
  return (await blogLinks(blogSlug)).basePath;
}
