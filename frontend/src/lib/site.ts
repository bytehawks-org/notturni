/** Public configuration of the instance (name, site URL, API URL), resolved **at runtime**.
 *
 * `NEXT_PUBLIC_*` is inlined into the client bundle during `next build`. An image built once
 * could not serve different domains (the browser would call the wrong host). Here the values are read
 * on the server from the container env (`NOCT_*`, the same as the ConfigMap). The RootLayout passes them to the
 * client with `SiteConfigProvider` → `setClientConfig`. The `NEXT_PUBLIC_*` variables remain as a fallback for
 * local development (compose passes them as build-args).
 *
 * Precedence:
 *   - site:  `NOCT_SITE_URL` → `https://{NOCT_INSTANCE_FQDN}` (only with `NOCT_APP_ENV=production`) →
 *            `NEXT_PUBLIC_SITE_URL` → `http://localhost:3000`
 *   - API:   `NOCT_API_PUBLIC_URL` → `NEXT_PUBLIC_API_URL` → site URL (same origin: the Ingress
 *            already routes `/api` to the backend)
 *   - name:  `NOCT_SITE_NAME` → "Notturni" (the name set in `/admin/seo` takes precedence, see layout).
 *   - mode:  `NOCT_DEPLOYMENT_MODE` = `solo` → "solo", any other value (or missing) → "platform".
 *   - subdomains: `NOCT_SUBDOMAINS_ENABLED`, default `true` if missing. `false|0|no|off` disables them
 *            (blogs stay reachable only path-based, `{siteUrl}/{slug}`). The solo package
 *            sets it explicitly to `false`. Here `solo` alone does NOT change the default. */
export interface SiteConfig {
  siteUrl: string;
  apiUrl: string;
  siteName: string;
  deploymentMode: "solo" | "platform";
  subdomainsEnabled: boolean;
}

export const DEFAULT_SITE_NAME = "Notturni";

const trimSlash = (v: string) => v.trim().replace(/\/+$/, "");

/** Values from the process env. On the server it reads `process.env` on every call (never inlined: they are not
 * `NEXT_PUBLIC_*`). On the client `NOCT_*` is `undefined`, and only the build-inlined fallbacks remain. */
function configFromEnv(): SiteConfig {
  const env = process.env;
  const publicSiteUrl = process.env.NEXT_PUBLIC_SITE_URL;
  const publicApiUrl = process.env.NEXT_PUBLIC_API_URL;
  const fqdn = env.NOCT_INSTANCE_FQDN?.trim();
  const siteUrl = trimSlash(
    env.NOCT_SITE_URL ||
      (env.NOCT_APP_ENV === "production" && fqdn ? `https://${fqdn}` : "") ||
      publicSiteUrl ||
      "http://localhost:3000",
  );
  const apiUrl = trimSlash(env.NOCT_API_PUBLIC_URL || publicApiUrl || siteUrl);
  return {
    siteUrl,
    apiUrl,
    siteName: env.NOCT_SITE_NAME?.trim() || DEFAULT_SITE_NAME,
    deploymentMode: env.NOCT_DEPLOYMENT_MODE?.trim().toLowerCase() === "solo" ? "solo" : "platform",
    subdomainsEnabled: !["false", "0", "no", "off"].includes((env.NOCT_SUBDOMAINS_ENABLED ?? "").trim().toLowerCase()),
  };
}

let clientConfig: SiteConfig | null = null;

/** Called by `SiteConfigProvider` during render, before the children (same value on every request). */
export function setClientConfig(config: SiteConfig) {
  clientConfig = config;
}

/** Always from the env on the server. In the browser, from the value passed by the layout. */
export function siteConfig(): SiteConfig {
  if (typeof window === "undefined") return configFromEnv();
  return clientConfig ?? configFromEnv();
}

/** Public site URL (SEO: metadataBase/canonical/sitemap.xml/robots.txt). */
export const siteUrl = () => siteConfig().siteUrl;

/** Host only (no scheme/port), to show `{slug}.{host}` in the directories. */
export const siteHost = () => new URL(siteConfig().siteUrl).hostname;

/** `true` for a host that is neither the site host nor one of its subdomains: in platform mode, the personal
 * domain of a Space. */
export function isSpaceDomainHost(hostname: string): boolean {
  const host = siteHost();
  const h = hostname.toLowerCase();
  // local addresses (development, a port-forward) are never a Space domain
  const local = h === "localhost" || /^[\d.]+$/.test(h) || h.includes(":") || h.startsWith("[");
  return siteConfig().deploymentMode === "platform" && !local && h !== host && !h.endsWith(`.${host}`);
}

/** Base URL of the API calls from the browser. On the personal domain of a Space the API is on the same
 * origin (the Ingress of the domain routes `/api` to the backend): its session cookies are host-only there. */
export const apiUrl = () => {
  if (typeof window !== "undefined" && isSpaceDomainHost(window.location.hostname)) return window.location.origin;
  return siteConfig().apiUrl;
};

/** Platform name from the env. The layout replaces it with the one from `/admin/seo` if set. */
export const siteName = () => siteConfig().siteName;

/** `true` if blogs can be served on `{slug}.{host}` (default). */
export const subdomainsEnabled = () => siteConfig().subdomainsEnabled;

/** `true` with `NOCT_DEPLOYMENT_MODE=solo`. */
export const isSolo = () => siteConfig().deploymentMode === "solo";

/** `true` if `blogSlug` is the primary blog of a solo instance. Its posts live at `/post/{postSlug}`. */
export const isPrimaryBlog = (blogSlug: string, primarySlug: string | null | undefined) =>
  isSolo() && !!primarySlug && primarySlug === blogSlug;

/** Public href of a blog page (`suffix` empty or starting with `/`), as `space_path_for` in the backend.
 * Primary blog in solo mode: `suffix`, or `/` if empty. Otherwise `/{blogSlug}{suffix}`. Usable in client components. */
export const spaceHref = (blogSlug: string, suffix: string, primarySlug: string | null | undefined) =>
  isPrimaryBlog(blogSlug, primarySlug) ? suffix || "/" : `/${blogSlug}${suffix}`;

/** Public href of a post. Primary blog in solo mode: `/post/{postSlug}`. Otherwise `/{blogSlug}/{postSlug}`. */
export const postHref = (blogSlug: string, postSlug: string, primarySlug: string | null | undefined) =>
  isPrimaryBlog(blogSlug, primarySlug) ? `/post/${postSlug}` : `/${blogSlug}/${postSlug}`;

/** Public address shown for a blog: `{slug}.{host}` with subdomains enabled, otherwise `{siteUrl}/{slug}`. */
export const blogAddress = (slug: string) => (subdomainsEnabled() ? `${slug}.${siteHost()}` : `${siteUrl()}/${slug}`);

/** `path` (a `/{slug}/...` permalink or space path) as served on the Space's own host: without the slug prefix
 * (`/` for the home). Same rule as `on_own_domain` in crates/noct-core/src/permalink.rs. */
export function onOwnDomain(slug: string, path: string): string {
  const prefix = `/${slug}`;
  if (path === prefix) return "/";
  if (path.startsWith(`${prefix}/`) || path.startsWith(`${prefix}?`)) return path.slice(prefix.length);
  return path;
}

type SpaceLike = { slug: string; custom_domain?: string | null } | null | undefined;

/** Canonical href of a Space page. A Space with an active personal domain (`custom_domain`) is served there:
 * `https://{domain}{path without the slug}`; otherwise `path` unchanged (relative, resolved by `metadataBase`). */
export function spaceCanonical(blog: SpaceLike, path: string): string {
  return blog?.custom_domain ? `https://${blog.custom_domain}${onOwnDomain(blog.slug, path)}` : path;
}

/** Absolute URL of a Space page (feeds, sitemaps): the personal domain when active, otherwise the site URL. */
export function spaceAbsoluteUrl(blog: SpaceLike, path: string): string {
  const canonical = spaceCanonical(blog, path);
  return canonical.startsWith("https://") ? canonical : `${siteUrl()}${path}`;
}
