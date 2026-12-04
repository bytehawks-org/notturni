import { NextRequest, NextResponse } from "next/server";
import { apiUrl, isSolo, siteHost, siteUrl, subdomainsEnabled } from "@/lib/site";
import { needsPrimarySlug, soloRoute } from "@/lib/solo-routing";

/** Origini per connect-src, derivate dagli URL reali configurati invece che
 * hardcodate su un dominio fisso — altrimenti il dev locale (frontend su
 * localhost:3000, API su localhost:8000, origini diverse) verrebbe bloccato
 * dalla stessa CSP pensata per la produzione. Il wildcard sui sottodomini
 * serve alle pagine blog (`{slug}.{host}`) che chiamano l'API sull'apex: con
 * `NOCT_SUBDOMAINS_ENABLED=false` non c'è e non viene emesso. */
function connectSrcOrigins(): string {
  const site = new URL(siteUrl());
  const api = new URL(apiUrl());
  const origins = new Set([`${site.protocol}//${site.host}`]);
  if (subdomainsEnabled()) origins.add(`${site.protocol}//*.${siteHost()}`);
  origins.add(`${api.protocol}//${api.host}`);
  return Array.from(origins).join(" ");
}

/** Origini pubbliche dello storage (`NOCT_S3_PUBLIC_URL`, `NOCT_LOCAL_STORAGE_PUBLIC_URL`, lette a runtime):
 * `https:` è già ammesso in `img-src`, ma in sviluppo gli oggetti stanno su http://localhost:9000 e la CSP li
 * bloccherebbe. L'origine dello storage locale uguale a quella del sito è già coperta da `'self'`. */
function storageOrigin(): string {
  const origins = new Set<string>();
  for (const value of [process.env.NOCT_S3_PUBLIC_URL, process.env.NOCT_LOCAL_STORAGE_PUBLIC_URL]) {
    try {
      if (value) origins.add(new URL(value).origin);
    } catch {
      // URL non valido: ignorato
    }
  }
  return Array.from(origins).join(" ");
}

/** Sottodomini dell'infrastruttura, mai risolti come blog. Stesso insieme di `INFRASTRUCTURE_SLUGS` in
 * crates/noct-blogs/src/rules.rs (un test lo verifica). Gli altri nomi riservati (es. `blog`) possono essere
 * assegnati da un amministratore e devono risolvere sul loro sottodominio. */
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

/** Names of platform routes: no space can use them, so their subdomain is never rewritten. */
const PLATFORM_ROUTE_SUBDOMAINS = new Set(["search", "users"]);

/** Primo segmento dei path *di piattaforma* (non del blog) raggiungibili
 * anche da un sottodominio — es. `foo.notturni.eu/login`. I componenti
 * pubblici del blog generano link relativi come `/login`, `/dashboard`,
 * `/?category=...`: senza questo bypass la riscrittura sotto li porterebbe
 * su `/{slug}/login` ecc., che non è una route del blog (sotto
 * `frontend/src/app/[blogSlug]/` esistono solo `[postSlug]`, `bibliografia`,
 * `link`, `media`, `pagina`, `pub`, `search`, `atom.xml`, `feed.xml`) e produrrebbe un
 * 404 o il feed sbagliato invece della pagina di piattaforma attesa.
 * Tenerla allineata alle route dirette sotto `frontend/src/app/`. */
const PLATFORM_ONLY_PATHS = new Set([
  "login",
  "register",
  "forgot-password",
  "dashboard",
  "admin",
  "blogs",
  "users",
  "u",
  "p",
]);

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

/** Content-Security-Policy con nonce per-richiesta (CLAUDE.md #6, Traefik
 * come ingress): script-src 'self' senza nonce/unsafe-inline blocca anche
 * gli script inline che Next.js stesso inietta per l'idratazione (payload
 * RSC in streaming) — non solo script di terze parti. Prima di questo
 * blocco la CSP viveva in k8s/middleware-security-headers.yaml (statica,
 * un solo script-src per tutte le richieste): impediva la idratazione di
 * React su ogni pagina, login/registrazione inclusi (bottoni non
 * rispondevano ai click). Spostata qui per avere un nonce diverso ad ogni
 * richiesta — l'app è già interamente a rendering dinamico (next-intl legge
 * un cookie per la lingua in ogni pagina), quindi nessun impatto sul poter
 * generare pagine statiche che oggi non ci sono già. `'strict-dynamic'`
 * permette a uno script già fidato (col nonce) di caricare altri script
 * (es. Turnstile carica script propri) senza dover nonce-are ciascuno;
 * https://challenges.cloudflare.com resta comunque nell'allowlist per i
 * browser meno recenti che non supportano strict-dynamic. Gli altri header
 * di sicurezza (HSTS, X-Frame-Options, nosniff, Referrer-Policy) restano in
 * k8s/middleware-security-headers.yaml, statici — solo CSP è di proprietà
 * dell'app da qui in poi. */
function cspHeaderValue(nonce: string): string {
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
    frame-ancestors 'none';
  `;
  return csp.replace(/\s{2,}/g, " ").trim();
}

/** Routing per sottodominio-per-blog (CLAUDE.md #6, ROADMAP.md "Blog utente
 * su nomeutente.notturni.eu"): {slug}.notturni.eu viene riscritto
 * internamente su /{slug}/..., la stessa route path-based già servita da
 * frontend/src/app/[blogSlug]/. Riscrittura (rewrite), non redirect: l'URL
 * mostrato al visitatore resta il sottodominio, l'app instrada solo
 * internamente — coerente con l'IngressRoute Traefik dinamico
 * (k8s/ingressroute.yaml) che porta qui *tutto* il traffico su
 * *.notturni.eu. */
export async function proxy(request: NextRequest) {
  const nonce = Buffer.from(crypto.randomUUID()).toString("base64");
  const csp = cspHeaderValue(nonce);

  const requestHeaders = new Headers(request.headers);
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

  // Sottodomini disattivati (`NOCT_SUBDOMAINS_ENABLED=false`): nessuna riscrittura, solo routing path-based.
  if (!subdomainsEnabled() || hostname === siteHost() || !hostname.endsWith(`.${siteHost()}`)) {
    return withCsp(NextResponse.next({ request: { headers: requestHeaders } }));
  }

  const subdomain = hostname.slice(0, -(siteHost().length + 1));
  // Un'etichetta con un punto (es. un sottodominio "annidato" inatteso) o
  // riservata non va mai interpretata come slug di un blog.
  if (!subdomain || subdomain.includes(".") || RESERVED_SUBDOMAINS.has(subdomain) || PLATFORM_ROUTE_SUBDOMAINS.has(subdomain)) {
    return withCsp(NextResponse.next({ request: { headers: requestHeaders } }));
  }

  const firstSegment = request.nextUrl.pathname.split("/")[1];
  if (PLATFORM_ONLY_PATHS.has(firstSegment)) {
    return withCsp(NextResponse.next({ request: { headers: requestHeaders } }));
  }

  const url = request.nextUrl.clone();
  url.pathname = `/${subdomain}${request.nextUrl.pathname}`;
  return withCsp(NextResponse.rewrite(url, { request: { headers: requestHeaders } }));
}

export const config = {
  // robots.txt e sitemap.xml passano dal proxy: sul portale restano quelli globali, su `{slug}.{dominio}` diventano
  // quelli dello Spazio (`/{slug}/robots.txt`, `/{slug}/sitemap.xml`).
  matcher: ["/((?!_next/|api/|favicon.ico|theme-init.js|manifest.webmanifest).*)"],
};
