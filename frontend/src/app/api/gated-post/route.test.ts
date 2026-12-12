import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { GET } from "@/app/api/gated-post/route";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({ getTranslations: () => Promise.resolve((key: string) => key) }));

const url = (query = "blog=circolo&post=ciao") => `http://localhost:3000/api/gated-post?${query}`;
const bearer = (token = "secret-token-123") => ({ headers: { authorization: `Bearer ${token}` } });

const upstreamPost = {
  id: "p1",
  title: "Titolo",
  author_display_name: "Ada",
  published_at: "2026-01-02T00:00:00Z",
  content: "Corpo **riservato** <script>alert(1)</script>",
  mentions_enabled: false,
  tags: [],
  notes: [],
};

beforeEach(() => {
  vi.stubEnv("NOCT_BACKEND_INTERNAL_URL", "http://backend.test:8000");
  vi.stubGlobal("fetch", vi.fn());
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

const me = () => Response.json({ id: "u1" });

describe("GET /api/gated-post", () => {
  it("answers 401 without calling the backend when there is no Bearer token", async () => {
    const res = await GET(new Request(url()));

    expect(res.status).toBe(401);
    expect(res.headers.get("Cache-Control")).toBe("private, no-store");
    expect(fetch).not.toHaveBeenCalled();
  });

  it("answers 400 when a parameter is missing", async () => {
    const res = await GET(new Request(url("blog=circolo"), bearer()));

    expect(res.status).toBe(400);
    expect(fetch).not.toHaveBeenCalled();
  });

  it("reads the post with the caller's token, never from the cache, and answers private, no-store", async () => {
    vi.mocked(fetch).mockResolvedValueOnce(me()).mockResolvedValueOnce(Response.json(upstreamPost));

    const res = await GET(new Request(url(), bearer()));

    expect(res.status).toBe(200);
    expect(res.headers.get("Cache-Control")).toBe("private, no-store");
    expect(res.headers.get("Vary")).toBe("Authorization, x-noct-post-unlock");
    const [target, init] = vi.mocked(fetch).mock.calls[1];
    expect(String(target)).toBe("http://backend.test:8000/api/v1/blogs/circolo/posts/ciao");
    expect(new Headers(init?.headers).get("authorization")).toBe("Bearer secret-token-123");
    expect(init?.cache).toBe("no-store");
    const body = (await res.json()) as { title: string; html: string };
    expect(body.title).toBe("Titolo");
    expect(body.html).toContain("<strong>riservato</strong>");
    expect(body.html).not.toContain("<script");
  });

  it("encodes the slugs it forwards", async () => {
    vi.mocked(fetch).mockResolvedValueOnce(me()).mockResolvedValueOnce(Response.json(upstreamPost));

    await GET(new Request(url("blog=a%2F..%2Fb&post=c%3Fd"), bearer()));

    expect(String(vi.mocked(fetch).mock.calls[1][0])).toBe("http://backend.test:8000/api/v1/blogs/a%2F..%2Fb/posts/c%3Fd");
  });

  it.each([
    [401, 401],
    [404, 404],
    [500, 502],
  ])("maps backend %i to %i, with no-store", async (backend, expected) => {
    vi.mocked(fetch).mockResolvedValueOnce(me()).mockResolvedValueOnce(new Response("{}", { status: backend }));

    const res = await GET(new Request(url(), bearer()));

    expect(res.status).toBe(expected);
    expect(res.headers.get("Cache-Control")).toBe("private, no-store");
  });

  it("answers 502 when the backend is unreachable", async () => {
    vi.mocked(fetch).mockResolvedValueOnce(me()).mockRejectedValueOnce(new Error("connect ECONNREFUSED"));

    const res = await GET(new Request(url(), bearer()));

    expect(res.status).toBe(502);
  });

  it("never logs the token", async () => {
    const spies = (["log", "info", "warn", "error", "debug"] as const).map((m) => vi.spyOn(console, m).mockImplementation(() => {}));
    vi.mocked(fetch).mockResolvedValueOnce(me()).mockResolvedValueOnce(Response.json(upstreamPost));
    await GET(new Request(url(), bearer()));
    vi.mocked(fetch).mockResolvedValueOnce(me()).mockRejectedValueOnce(new Error("boom"));
    await GET(new Request(url(), bearer()));
    vi.mocked(fetch).mockResolvedValueOnce(me()).mockResolvedValueOnce(new Response("{}", { status: 500 }));
    await GET(new Request(url(), bearer()));

    for (const spy of spies) {
      expect(JSON.stringify(spy.mock.calls)).not.toContain("secret-token-123");
    }
  });

  it("rejects a token the backend does not accept, before reading or rendering any post", async () => {
    vi.mocked(fetch).mockResolvedValueOnce(new Response("{}", { status: 401 }));

    const res = await GET(new Request(url(), bearer("x")));

    expect(res.status).toBe(401);
    expect(res.headers.get("Cache-Control")).toBe("private, no-store");
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(String(vi.mocked(fetch).mock.calls[0][0])).toBe("http://backend.test:8000/api/v1/auth/me");
  });

  it("answers 502 when the session check cannot be done", async () => {
    vi.mocked(fetch).mockRejectedValueOnce(new Error("connect ECONNREFUSED"));

    const res = await GET(new Request(url(), bearer()));

    expect(res.status).toBe(502);
  });

  it.each([".", "..", "a\u0000b", "x".repeat(201)])("rejects the slug %j with 400 and no backend call", async (bad) => {
    const res = await GET(new Request(url(`blog=circolo&post=${encodeURIComponent(bad)}`), bearer()));
    const res2 = await GET(new Request(url(`blog=${encodeURIComponent(bad)}&post=ciao`), bearer()));

    expect(res.status).toBe(400);
    expect(res2.status).toBe(400);
    expect(fetch).not.toHaveBeenCalled();
  });

  it("answers 429 with Retry-After once one address exceeds 60 calls a minute", async () => {
    const from = (ip: string) => new Request(url(), { headers: { "x-forwarded-for": ip } });
    for (let i = 0; i < 60; i++) expect((await GET(from("203.0.113.77"))).status).toBe(401);
    const res = await GET(from("203.0.113.77"));
    expect(res.status).toBe(429);
    expect(Number(res.headers.get("retry-after"))).toBeGreaterThan(0);
    expect((await GET(from("203.0.113.78"))).status).toBe(401);
    expect(fetch).not.toHaveBeenCalled();
  });

  describe("password-protected posts", () => {
    const token = `${"a".repeat(8)}-${"b".repeat(4)}-${"c".repeat(4)}-${"d".repeat(4)}-${"e".repeat(12)}.1999999999.${"f".repeat(64)}`;
    const withUnlock = (value = token) => ({ headers: { "x-noct-post-unlock": value } });

    it("forwards a well-formed unlock token without a session check", async () => {
      vi.mocked(fetch).mockResolvedValueOnce(Response.json({ ...upstreamPost, password_protected: true, locked: false }));

      const res = await GET(new Request(url(), withUnlock()));

      expect(res.status).toBe(200);
      expect(fetch).toHaveBeenCalledTimes(1);
      const [, init] = vi.mocked(fetch).mock.calls[0];
      expect(new Headers(init?.headers).get("x-noct-post-unlock")).toBe(token);
      expect(new Headers(init?.headers).get("authorization")).toBeNull();
    });

    it("answers 401 for a malformed unlock token, without calling the backend", async () => {
      const res = await GET(new Request(url(), withUnlock("x.1.00")));

      expect(res.status).toBe(401);
      expect(fetch).not.toHaveBeenCalled();
    });

    it("answers 403 when the post stays locked", async () => {
      vi.mocked(fetch).mockResolvedValueOnce(Response.json({ ...upstreamPost, content: "", password_protected: true, locked: true }));

      const res = await GET(new Request(url(), withUnlock()));

      expect(res.status).toBe(403);
    });

    it("does not render a post that is not protected with only an unlock token", async () => {
      vi.mocked(fetch).mockResolvedValueOnce(Response.json({ ...upstreamPost, password_protected: false, locked: false }));

      const res = await GET(new Request(url(), withUnlock()));

      expect(res.status).toBe(403);
    });
  });
});
