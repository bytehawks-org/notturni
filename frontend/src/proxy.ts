import { NextRequest, NextResponse } from "next/server";
import { SPACE_DOMAIN_HEADER } from "@/lib/space-domain";
import { apiUrl, isSolo, onOwnDomain, siteHost, siteUrl, subdomainsEnabled } from "@/lib/site";
import { needsPrimarySlug, soloRoute } from "@/lib/solo-routing";

/** Origins for `connect-src`, derived from the configured URLs instead of a hardcoded domain.
 * Otherwise local development (frontend on localhost:3000, API on localhost:8000, different origins)
 * would be blocked by the CSP meant for production. The subdomain wildcard serves the blog pages
 * (`{slug}.{host}`) that call the API on the apex. With `NOCT_SUBDOMAINS_ENABLED=false` it is absent and not emitted. */
function connectSrcOrigins(): string {
  const site = new URL(siteUrl());
  const api = new URL(apiUrl());
  const origins = new Set([`${site.protocol}//${site.host}`]);
  if (subdomainsEnabled()) origins.add(`${site.protocol}//*.${siteHost()}`);
  origins.add(`${api.protocol}//${api.host}`);
  return Array.from(origins).join(" ");
}

/** Public storage origins (`NOCT_S3_PUBLIC_URL`, `NOCT_LOCAL_STORAGE_PUBLIC_URL`, read at runtime) and the
 * API origin (`NOCT_API_PUBLIC_URL`), which serves the media of non-public spaces.
 * `https:` is already allowed in `img-src`, but in development the objects live on http://localhost:9000
 * and the CSP would block them. A local storage origin equal to the site origin is already covered by `'self'`. */
function storageOrigin(): string {
  const origins = new Set<string>();
  for (const value of [
    process.env.NOCT_S3_PUBLIC_URL,
    process.env.NOCT_LOCAL_STORAGE_PUBLIC_URL,
    process.env.NOCT_API_PUBLIC_URL,
  ]) {
    try {
      // `https:` is already in `img-src`: only plain-HTTP origins (development) need listing
      const url = value ? new URL(value) : null;
      if (url?.protocol === "http:") origins.add(url.origin);
    } catch {
      // Invalid URL: ignored
    }
  }
  return Array.from(origins).join(" ");
}

/** Infrastructure subdomains, never resolved as blogs. Same set as `INFRASTRUCTURE_SLUGS` in
 * crates/noct-blogs/src/rules.rs (a test checks it). Other reserved names (for example `blog`) can be
 * assigned by an administrator and must resolve on their own subdomain. */
const RESERVED_SUBDOMAINS = new Set([
  "www",
  "mail",
  "api",
  "admin",
  "s3",
  "monitor",
  "stats",
  "status",
]);

/** Names of platform routes. No blog can use them, so their subdomain is never rewritten. */
const PLATFORM_ROUTE_SUBDOMAINS = new Set(["search", "users"]);

/** First segment of the *platform* paths (not blog paths) that are also reachable
 * from a subdomain, for example `foo.notturni.eu/login`. Public blog components generate relative links
 * such as `/login`, `/dashboard`, `/?category=...`. Without this bypass the rewrite below would send them
 * to `/{slug}/login` and so on, which is not a blog route (under
 * `frontend/src/app/[blogSlug]/` only `[postSlug]`, `bibliografia`,
 * `link`, `media`, `archivio`, `pagina`, `pub`, `search`, `wiki`, `cronologia`, `versioni`, `atom.xml`, `feed.xml` exist). That would produce a
 * 404 or the wrong feed instead of the expected platform page.
 * Keep it aligned with the direct routes under `frontend/src/app/`. */
const PLATFORM_ONLY_PATHS = new Set([
  "login",
  "register",
  "forgot-password",
  "dashboard",
  "anteprima",
  "admin",
  "blogs",
  "users",
  "u",
  "p",
]);

/** Page that redeems a sign-in code on the personal domain of a Space. */
const DOMAIN_SIGN_IN_PATH = "accesso-dominio";

const PRIMARY_SLUG_TTL_MS = 30_000;
const PRIMARY_SLUG_TIMEOUT_MS = 2_000;

let primarySlugCache: { slug: string; expiresAt: number } | null = null;

/** Primary blog slug from `GET /api/v1/config`, cached for a short time in this process. Failures and a missing
 * slug (before the first registration) are not cached. `null`: the proxy passes the request through. */
async function primarySlug(): Promise<string | null> {
  if (primarySlugCache && Date.now() < primarySlugCache.expiresAt) return primarySlugCache.slug;
  const backend =
    process.env.NOCT_BACKEND_INTERNAL_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8000";
  try {
    const res = await fetch(`${backend}/api/v1/config`, {
      cache: "no-store",
      signal: AbortSignal.timeout(PRIMARY_SLUG_TIMEOUT_MS),
    });
    if (!res.ok) return null;
    const slug = ((await res.json()) as { primary_blog_slug?: unknown } | null)?.primary_blog_slug;
    if (typeof slug !== "string" || !slug) return null;
    primarySlugCache = { slug, expiresAt: Date.now() + PRIMARY_SLUG_TTL_MS };
    return slug;
  } catch {
    return null;
  }
}

const DOMAINS_TTL_MS = 30_000;
/** A failed read is retried after this, not on every request. */
const DOMAINS_RETRY_MS = 5_000;

interface SpaceDomains {
  bySlug: Map<string, string>;
  byDomain: Map<string, string>;
}

let domainsCache: { value: SpaceDomains; expiresAt: number } | null = null;

/** Active personal domains of the Spaces (`GET /api/v1/domains`), cached for a short time in this process.
 * On error: the last known list (or none) until the retry. Platform mode only: solo has no Space domains. */
async function spaceDomains(): Promise<SpaceDomains> {
  if (domainsCache && Date.now() < domainsCache.expiresAt) return domainsCache.value;
  const backend =
    process.env.NOCT_BACKEND_INTERNAL_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8000";
  try {
    const res = await fetch(`${backend}/api/v1/domains`, {
      cache: "no-store",
      signal: AbortSignal.timeout(PRIMARY_SLUG_TIMEOUT_MS),
    });
    // 404: module off, no domain is served
    const rows = res.ok ? ((await res.json()) as { domain: string; slug: string }[]) : res.status === 404 ? [] : null;
    if (!Array.isArray(rows)) throw new Error(`domains: ${res.status}`);
    const value = {
      bySlug: new Map(rows.map((r) => [r.slug, r.domain])),
      byDomain: new Map(rows.map((r) => [r.domain, r.slug])),
    };
    domainsCache = { value, expiresAt: Date.now() + DOMAINS_TTL_MS };
    return value;
  } catch {
    const value = domainsCache?.value ?? { bySlug: new Map(), byDomain: new Map() };
    domainsCache = { value, expiresAt: Date.now() + DOMAINS_RETRY_MS };
    return value;
  }
}

/** Test hook: forgets the cached primary slug. */
export function resetPrimarySlugCache() {
  primarySlugCache = null;
}

/** Test hook: forgets the cached domain list. */
export function resetSpaceDomainsCache() {
  domainsCache = null;
}

/** Content-Security-Policy with a per-request nonce (CLAUDE.md #6, Traefik as ingress).
 * `script-src 'self'` without nonce or `unsafe-inline` also blocks the inline scripts that Next.js
 * injects for hydration (streaming RSC payload), not only third-party scripts. Before this change
 * the CSP lived in k8s/middleware-security-headers.yaml (static, one `script-src` for all requests).
 * It stopped React hydration on every page, login and registration included (buttons did not
 * respond to clicks). It moved here to get a different nonce for each request. The app already
 * renders dynamically (next-intl reads a language cookie on every page), so this does not affect
 * static pages, which do not exist today. `'strict-dynamic'` lets a trusted script (with the nonce)
 * load other scripts (for example, Turnstile loads its own scripts) without a nonce for each one.
 * https://challenges.cloudflare.com stays in the allowlist for older browsers that do not support
 * strict-dynamic. The other security headers (HSTS, X-Frame-Options, nosniff, Referrer-Policy) stay in
 * k8s/middleware-security-headers.yaml, static. From now on, only the CSP belongs to the app. */
function cspHeaderValue(nonce: string, framable = false): string {
  // the live preview of the visual builder shows the page in a frame of the dashboard (platform host)
  const ancestors = framable ? `'self' ${new URL(siteUrl()).origin}` : "'none'";
  const csp = `
    default-src 'self';
    img-src 'self' data: https: ${storageOrigin()};
    style-src 'self' 'unsafe-inline';
    script-src 'self' 'nonce-${nonce}' 'strict-dynamic' https://challenges.cloudflare.com;
    frame-src https://challenges.cloudflare.com;
    font-src 'self' data:;
    connect-src 'self' ${connectSrcOrigins()} https://challenges.cloudflare.com;
    base-uri 'self';
    form-action 'self';
    frame-ancestors ${ancestors};
  `;
  return csp.replace(/\s{2,}/g, " ").trim();
}

/** Routing for one subdomain per blog (CLAUDE.md #6, ROADMAP.md "User blog
 * on username.notturni.eu"). `{slug}.notturni.eu` is rewritten internally to `/{slug}/...`,
 * the same path-based route already served by frontend/src/app/[blogSlug]/. This is a rewrite, not a redirect:
 * the URL shown to the visitor stays the subdomain, and the app routes only internally. This matches the
 * dynamic Traefik IngressRoute (k8s/ingressroute.yaml), which sends *all* traffic on
 * *.notturni.eu here. */
export async function proxy(request: NextRequest) {
  const nonce = Buffer.from(crypto.randomUUID()).toString("base64");
  // a page with a preview token of the builder may be framed by the platform (X-Frame-Options of the
  // ingress is ignored by browsers when the CSP has `frame-ancestors`)
  const framable = /^[0-9a-f]{64}$/.test(request.nextUrl.searchParams.get("layout_preview") ?? "");
  const csp = cspHeaderValue(nonce, framable);

  const requestHeaders = new Headers(request.headers);
  // Set only below, for a request on a Space personal domain: never trusted from the client
  requestHeaders.delete(SPACE_DOMAIN_HEADER);
  requestHeaders.set("x-nonce", nonce);
  requestHeaders.set("Content-Security-Policy", csp);

  const host = request.headers.get("host") ?? "";
  const hostname = host.split(":")[0];

  const withCsp = (response: NextResponse) => {
    response.headers.set("Content-Security-Policy", csp);
    return response;
  };

  // Solo mode: the primary blog subpages live at the root (see `lib/solo-routing.ts`). With subdomains active this
  // applies to the apex host only; without them every host serves the site.
  const { pathname } = request.nextUrl;
  if (isSolo() && (!subdomainsEnabled() || hostname === siteHost()) && needsPrimarySlug(pathname)) {
    const route = soloRoute(pathname, await primarySlug());
    if (route.type === "none") return withCsp(NextResponse.next({ request: { headers: requestHeaders } }));
    // Only the path changes: origin and query string stay those of the request.
    const url = request.nextUrl.clone();
    url.pathname = route.pathname;
    return withCsp(
      route.type === "redirect"
        ? NextResponse.redirect(url, 308)
        : NextResponse.rewrite(url, { request: { headers: requestHeaders } }),
    );
  }

  // Personal domains of the Spaces (platform mode). The domain is the canonical address of its Space.
  if (!isSolo()) {
    const onPlatformHost =
      hostname === siteHost() || (subdomainsEnabled() && hostname.endsWith(`.${siteHost()}`));
    const firstSegment = pathname.split("/")[1] ?? "";
    const search = request.nextUrl.search;
    if (!onPlatformHost) {
      const slug = (await spaceDomains()).byDomain.get(hostname);
      if (slug) {
        // Login, dashboard, profiles...: platform pages, on the platform host (its session cookie lives there)
        // Sign-in for the domain: on the platform, then back here with a one-time code (`/accesso-dominio`)
        if (firstSegment === "login") {
          const target = new URL(`${siteUrl()}/login`);
          target.searchParams.set("domain", hostname);
          const next = request.nextUrl.searchParams.get("next");
          if (next) target.searchParams.set("next", next);
          return withCsp(NextResponse.redirect(target.toString(), 307));
        }
        if (PLATFORM_ONLY_PATHS.has(firstSegment)) return withCsp(NextResponse.redirect(`${siteUrl()}${pathname}${search}`, 308));
        // Redeem page of the code: served as is, not as a page of the Space
        if (firstSegment === DOMAIN_SIGN_IN_PATH) return withCsp(NextResponse.next({ request: { headers: requestHeaders } }));
        // `/{slug}/...` on the own domain: the same page without the slug
        const own = onOwnDomain(slug, pathname);
        if (own !== pathname) {
          const url = request.nextUrl.clone();
          url.pathname = own;
          return withCsp(NextResponse.redirect(url, 308));
        }
        const url = request.nextUrl.clone();
        url.pathname = pathname === "/" ? `/${slug}` : `/${slug}${pathname}`;
        requestHeaders.set(SPACE_DOMAIN_HEADER, hostname);
        return withCsp(NextResponse.rewrite(url, { request: { headers: requestHeaders } }));
      }
    } else if (!PLATFORM_ONLY_PATHS.has(firstSegment)) {
      // Platform addresses of a Space with a domain, `{slug}.{host}/x` and `{host}/{slug}/x`: 308 to the domain
      const sub = hostname === siteHost() ? "" : hostname.slice(0, -(siteHost().length + 1));
      const slug = sub || firstSegment;
      const domain = slug && !RESERVED_SUBDOMAINS.has(slug) ? (await spaceDomains()).bySlug.get(slug) : undefined;
      if (domain) {
        const rest = sub ? pathname : onOwnDomain(slug, pathname);
        return withCsp(NextResponse.redirect(`https://${domain}${rest}${search}`, 308));
      }
    }
  }

  // Subdomains disabled (`NOCT_SUBDOMAINS_ENABLED=false`): no rewrite, path-based routing only.
  if (!subdomainsEnabled() || hostname === siteHost() || !hostname.endsWith(`.${siteHost()}`)) {
    return withCsp(NextResponse.next({ request: { headers: requestHeaders } }));
  }

  const subdomain = hostname.slice(0, -(siteHost().length + 1));
  // A label with a dot (for example an unexpected nested subdomain) or a reserved label
  // must never be read as a blog slug.
  if (!subdomain || subdomain.includes(".") || RESERVED_SUBDOMAINS.has(subdomain) || PLATFORM_ROUTE_SUBDOMAINS.has(subdomain)) {
    return withCsp(NextResponse.next({ request: { headers: requestHeaders } }));
  }

  const firstSegment = request.nextUrl.pathname.split("/")[1];
  if (PLATFORM_ONLY_PATHS.has(firstSegment)) {
    return withCsp(NextResponse.next({ request: { headers: requestHeaders } }));
  }

  // Solo: the posts of the primary blog live at `/post/{slug}` on the main host. On the primary's subdomain the
  // rewrite would give `/{primary}/post/{slug}`, which is no route: send the reader to the canonical address.
  if (isSolo() && request.nextUrl.pathname.startsWith("/post/") && subdomain === (await primarySlug())) {
    return withCsp(NextResponse.redirect(`${siteUrl()}${request.nextUrl.pathname}${request.nextUrl.search}`, 308));
  }

  const url = request.nextUrl.clone();
  url.pathname = `/${subdomain}${request.nextUrl.pathname}`;
  return withCsp(NextResponse.rewrite(url, { request: { headers: requestHeaders } }));
}

export const config = {
  // robots.txt and sitemap.xml pass through the proxy: on the portal they stay the global ones, on `{slug}.{domain}`
  // they become the Space ones (`/{slug}/robots.txt`, `/{slug}/sitemap.xml`).
  matcher: ["/((?!_next/|api/|favicon.ico|theme-init.js|manifest.webmanifest).*)"],
};
