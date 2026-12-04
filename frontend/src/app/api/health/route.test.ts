import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { GET } from "@/app/api/health/route";

const url = (query = "") => `http://localhost:3000/api/health${query}`;

beforeEach(() => {
  vi.stubEnv("NOCT_BACKEND_INTERNAL_URL", "http://backend.test:8000");
  vi.stubGlobal("fetch", vi.fn());
});

afterEach(() => vi.unstubAllGlobals());

describe("GET /api/health (shallow)", () => {
  it("returns 200 ok without calling the backend", async () => {
    const res = await GET(new Request(url()));
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ status: "ok" });
    expect(res.headers.get("Cache-Control")).toBe("no-store");
    expect(fetch).not.toHaveBeenCalled();
  });

  it("treats deep=0 as shallow", async () => {
    const res = await GET(new Request(url("?deep=0")));
    expect(res.status).toBe(200);
    expect(fetch).not.toHaveBeenCalled();
  });
});

describe("GET /api/health?deep=1", () => {
  it("returns 200 when the backend health endpoint answers 2xx", async () => {
    vi.mocked(fetch).mockResolvedValue(new Response("{}", { status: 200 }));
    const res = await GET(new Request(url("?deep=1")));
    expect(res.status).toBe(200);
    expect(fetch).toHaveBeenCalledWith("http://backend.test:8000/api/v1/health", expect.objectContaining({ cache: "no-store" }));
    expect(res.headers.get("Cache-Control")).toBe("no-store");
  });

  it("returns 503 when the backend answers 5xx", async () => {
    vi.mocked(fetch).mockResolvedValue(new Response("", { status: 503 }));
    const res = await GET(new Request(url("?deep=1")));
    expect(res.status).toBe(503);
    expect(await res.json()).toEqual({ status: "unavailable" });
  });

  it("returns 503 when the backend is unreachable, without leaking the URL", async () => {
    vi.mocked(fetch).mockRejectedValue(new TypeError("fetch failed: backend.test:8000 ECONNREFUSED"));
    const res = await GET(new Request(url("?deep=1")));
    const body = await res.text();
    expect(res.status).toBe(503);
    expect(body).not.toContain("backend.test");
    expect(body).not.toContain("8000");
  });

  it("uses the public API URL when the internal one is not set", async () => {
    vi.stubEnv("NOCT_BACKEND_INTERNAL_URL", "");
    vi.stubEnv("NEXT_PUBLIC_API_URL", "http://api.test");
    vi.mocked(fetch).mockResolvedValue(new Response("{}", { status: 200 }));
    await GET(new Request(url("?deep=1")));
    expect(fetch).toHaveBeenCalledWith("http://api.test/api/v1/health", expect.anything());
  });
});
