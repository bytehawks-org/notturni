import { NextRequest } from "next/server";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { proxy, resetPrimarySlugCache, resetSpaceDomainsCache } from "@/proxy";

function req(host: string, path = "/") {
  return new NextRequest(`http://${host}${path}`, { headers: { host } });
}

const connectSrc = (res: Response) =>
  (res.headers.get("Content-Security-Policy") ?? "").match(/connect-src ([^;]*);/)?.[1] ?? "";

let domains: { domain: string; slug: string }[] = [];

beforeEach(() => {
  domains = [];
  resetSpaceDomainsCache();
  resetPrimarySlugCache();
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) =>
      String(url).endsWith("/api/v1/domains") ? Response.json(domains) : new Response("{}", { status: 404 }),
    ),
  );
  vi.stubEnv("NOCT_SITE_URL", "https://example.com");
  vi.stubEnv("NOCT_API_PUBLIC_URL", "https://example.com");
  vi.stubEnv("NOCT_SUBDOMAINS_ENABLED", "");
});

afterEach(() => {
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
});

describe("proxy with subdomains enabled (default)", () => {
  it("rewrites {slug}.{host} to /{slug}", async () => {
    const res = await proxy(req("foo.example.com", "/post-1"));
    expect(res.headers.get("x-middleware-rewrite")).toContain("/foo/post-1");
  });

  it("keeps platform-only paths and the apex untouched", async () => {
    expect((await proxy(req("foo.example.com", "/login"))).headers.get("x-middleware-rewrite")).toBeNull();
    expect((await proxy(req("example.com", "/foo"))).headers.get("x-middleware-rewrite")).toBeNull();
  });

  it("does not rewrite reserved subdomains", async () => {
    expect((await proxy(req("www.example.com", "/"))).headers.get("x-middleware-rewrite")).toBeNull();
  });

  it("skips every infrastructure and platform route subdomain and resolves assignable reserved names", async () => {
    for (const name of ["www", "mail", "api", "admin", "s3", "monitor", "stats", "status", "search", "users"]) {
      expect((await proxy(req(`${name}.example.com`))).headers.get("x-middleware-rewrite")).toBeNull();
    }
    for (const name of ["blog", "journal", "ab"]) {
      expect((await proxy(req(`${name}.example.com`, "/post-1"))).headers.get("x-middleware-rewrite")).toContain(`/${name}/post-1`);
    }
  });

  it("includes the wildcard origin in connect-src", async () => {
    expect(connectSrc(await proxy(req("example.com")))).toContain("https://*.example.com");
  });
});

describe("proxy with subdomains disabled", () => {
  beforeEach(() => vi.stubEnv("NOCT_SUBDOMAINS_ENABLED", "false"));

  it("never rewrites by host", async () => {
    const res = await proxy(req("foo.example.com", "/post-1"));
    expect(res.headers.get("x-middleware-rewrite")).toBeNull();
    expect(res.headers.get("x-middleware-next")).toBe("1");
  });

  it("has no wildcard origin in connect-src but keeps the site and API origins", async () => {
    const value = connectSrc(await proxy(req("foo.example.com")));
    expect(value).not.toContain("*.");
    expect(value).toContain("'self' https://example.com");
  });

  it("still sets a per-request nonce CSP", async () => {
    const csp = (await proxy(req("example.com"))).headers.get("Content-Security-Policy") ?? "";
    expect(csp).toMatch(/script-src 'self' 'nonce-[^']+' 'strict-dynamic'/);
  });
});

describe("frame-ancestors", () => {
  it("forbids framing, except a page with a preview token of the builder (platform origin only)", async () => {
    const csp = async (path: string) => (await proxy(req("example.com", path))).headers.get("Content-Security-Policy") ?? "";
    expect(await csp("/diario")).toContain("frame-ancestors 'none';");
    expect(await csp("/diario?layout_preview=xyz")).toContain("frame-ancestors 'none';");
    expect(await csp(`/diario?layout_preview=${"a".repeat(64)}`)).toContain("frame-ancestors 'self' https://example.com;");
  });
});

describe("storage origins in img-src", () => {
  it("adds the S3 and local storage public origins", async () => {
    vi.stubEnv("NOCT_S3_PUBLIC_URL", "http://192.168.1.10:9000/bucket");
    vi.stubEnv("NOCT_LOCAL_STORAGE_PUBLIC_URL", "http://192.168.1.11:8080/media");
    const csp = (await proxy(req("example.com"))).headers.get("Content-Security-Policy") ?? "";
    expect(csp).toContain("img-src 'self' data: https: http://192.168.1.10:9000 http://192.168.1.11:8080;");
  });

  it("adds the API origin, which serves the media of non-public spaces", async () => {
    vi.stubEnv("NOCT_S3_PUBLIC_URL", "");
    vi.stubEnv("NOCT_LOCAL_STORAGE_PUBLIC_URL", "");
    vi.stubEnv("NOCT_API_PUBLIC_URL", "http://192.168.1.12:8000");
    const csp = (await proxy(req("example.com"))).headers.get("Content-Security-Policy") ?? "";
    expect(csp).toContain("img-src 'self' data: https: http://192.168.1.12:8000;");
  });
});

describe("personal domains of the Spaces", () => {
  beforeEach(() => {
    domains = [{ domain: "foo.example.org", slug: "foo" }];
  });

  const location = (res: Response) => res.headers.get("location");

  it("serves the Space on its domain and marks the request", async () => {
    const res = await proxy(req("foo.example.org", "/post-1"));
    expect(res.headers.get("x-middleware-rewrite")).toContain("/foo/post-1");
    expect(res.headers.get("x-middleware-request-x-noct-space-domain")).toBe("foo.example.org");
    expect((await proxy(req("foo.example.org", "/"))).headers.get("x-middleware-rewrite")).toMatch(/\/foo$/);
  });

  it("sends platform pages to the platform host and drops the slug from own-domain paths", async () => {
    const login = await proxy(req("foo.example.org", "/login?next=/x"));
    expect([login.status, location(login)]).toEqual([307, "https://example.com/login?domain=foo.example.org&next=%2Fx"]);
    const dashboard = await proxy(req("foo.example.org", "/dashboard?x=1"));
    expect([dashboard.status, location(dashboard)]).toEqual([308, "https://example.com/dashboard?x=1"]);
    const redeem = await proxy(req("foo.example.org", "/accesso-dominio?code=abc"));
    expect([redeem.status, redeem.headers.get("x-middleware-rewrite")]).toEqual([200, null]);
    const prefixed = await proxy(req("foo.example.org", "/foo/post-1"));
    expect([prefixed.status, location(prefixed)]).toEqual([308, "http://foo.example.org/post-1"]);
  });

  it("redirects the platform addresses of the Space to its domain", async () => {
    const sub = await proxy(req("foo.example.com", "/post-1?x=1"));
    expect([sub.status, location(sub)]).toEqual([308, "https://foo.example.org/post-1?x=1"]);
    const path = await proxy(req("example.com", "/foo/post-1"));
    expect([path.status, location(path)]).toEqual([308, "https://foo.example.org/post-1"]);
    const home = await proxy(req("example.com", "/foo"));
    expect(location(home)).toBe("https://foo.example.org/");
    // platform pages on the Space subdomain and other Spaces stay where they are
    expect((await proxy(req("foo.example.com", "/dashboard"))).status).not.toBe(308);
    expect((await proxy(req("bar.example.com", "/post-1"))).headers.get("x-middleware-rewrite")).toContain("/bar/post-1");
    expect((await proxy(req("example.com", "/bar/post-1"))).status).not.toBe(308);
  });

  it("ignores unknown hosts and a forged marker header", async () => {
    const res = await proxy(
      new NextRequest("http://other.example.net/x", { headers: { host: "other.example.net", "x-noct-space-domain": "evil" } }),
    );
    expect(res.headers.get("x-middleware-rewrite")).toBeNull();
    expect(res.headers.get("x-middleware-request-x-noct-space-domain")).toBeNull();
  });

  it("passes requests through when the backend is down and no list is known", async () => {
    vi.stubGlobal("fetch", vi.fn(async () => { throw new Error("down"); }));
    expect((await proxy(req("foo.example.org", "/"))).headers.get("x-middleware-rewrite")).toBeNull();
    expect((await proxy(req("example.com", "/foo/post-1"))).status).not.toBe(308);
  });

  it("does nothing in solo mode", async () => {
    vi.stubEnv("NOCT_DEPLOYMENT_MODE", "solo");
    const res = await proxy(req("foo.example.org", "/post-1"));
    expect(res.headers.get("x-middleware-rewrite")).toBeNull();
  });
});

describe("solo with subdomains: the primary blog posts", () => {
  beforeEach(() => {
    vi.stubEnv("NOCT_DEPLOYMENT_MODE", "solo");
    vi.stubEnv("NOCT_SUBDOMAINS_ENABLED", "true");
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string) =>
        String(url).endsWith("/api/v1/config")
          ? Response.json({ primary_blog_slug: "diario" })
          : new Response("{}", { status: 404 }),
      ),
    );
  });

  it("redirects /post/<slug> on the primary subdomain to the main host", async () => {
    const res = await proxy(req("diario.example.com", "/post/primo?x=1"));
    expect([res.status, res.headers.get("location")]).toEqual([308, "https://example.com/post/primo?x=1"]);
  });

  it("keeps the other paths and the other blogs on their subdomain", async () => {
    expect((await proxy(req("diario.example.com", "/primo"))).headers.get("x-middleware-rewrite")).toContain("/diario/primo");
    const other = await proxy(req("altro.example.com", "/post/primo"));
    expect(other.status).not.toBe(308);
    expect(other.headers.get("x-middleware-rewrite")).toContain("/altro/post/primo");
  });
});
