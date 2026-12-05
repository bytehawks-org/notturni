import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));

import { AccessRequiredError } from "@/lib/access-required";
import {
  SearchRateLimitedError,
  getPublicBlog,
  getPublicBlogPosts,
  getPublicPostByPermalink,
  getPublicUserFollowers,
  searchBlogPosts,
  searchPosts,
} from "@/lib/server-api";
import { mockHeaders } from "@/test/next-mocks";

vi.mock("next-intl/server", () => ({ getLocale: vi.fn(async () => "en") }));

const fetchMock = vi.fn<typeof fetch>();

beforeEach(() => {
  fetchMock.mockReset();
  vi.stubGlobal("fetch", fetchMock);
});

function respond(status: number) {
  fetchMock.mockResolvedValue(new Response("[]", { status }));
}

function sentHeaders() {
  return new Headers(fetchMock.mock.calls[0][1]?.headers);
}

describe.each([
  ["searchPosts", () => searchPosts("foo")],
  ["searchBlogPosts", () => searchBlogPosts("bar", "foo")],
])("%s", (_name, search) => {
  it("forwards the incoming x-forwarded-for chain unchanged", async () => {
    mockHeaders.set("x-forwarded-for", "198.51.100.7, 192.168.0.2");
    mockHeaders.set("cookie", "foo=bar");
    respond(200);

    await expect(search()).resolves.toEqual([]);

    expect([...sentHeaders()]).toEqual([
      ["accept-language", "en"],
      ["x-forwarded-for", "198.51.100.7, 192.168.0.2"],
    ]);
    expect(fetchMock.mock.calls[0][1]?.cache).toBe("no-store");
  });

  it("sends only the UI language when the request has no forwarded chain", async () => {
    respond(200);

    await search();

    expect([...sentHeaders()]).toEqual([["accept-language", "en"]]);
  });

  it("reports 429 as a distinct error", async () => {
    respond(429);

    await expect(search()).rejects.toBeInstanceOf(SearchRateLimitedError);
  });

  it("reports other failures as a generic error", async () => {
    respond(500);

    const error = await search().catch((e: unknown) => e);

    expect(error).toBeInstanceOf(Error);
    expect(error).not.toBeInstanceOf(SearchRateLimitedError);
  });
});

describe("searchBlogPosts", () => {
  it("returns null on 404", async () => {
    respond(404);

    await expect(searchBlogPosts("bar", "foo")).resolves.toBeNull();
  });
});

const gatedBody = () =>
  new Response(JSON.stringify({ detail: "Accesso richiesto.", code: "access_required", requires: "login" }), { status: 401 });

describe.each([
  ["getPublicPostByPermalink", (gate?: boolean) => getPublicPostByPermalink("circolo", "ciao", { gate })],
  ["getPublicBlog", (gate?: boolean) => getPublicBlog("circolo", { gate })],
  ["getPublicBlogPosts", (gate?: boolean) => getPublicBlogPosts("circolo", { gate })],
])("%s and access_required", (_name, read) => {
  it("with gate: turns 401 access_required into AccessRequiredError", async () => {
    fetchMock.mockResolvedValue(gatedBody());

    await expect(read(true)).rejects.toBeInstanceOf(AccessRequiredError);
  });

  it("without gate: treats 401 access_required as not found, like before (feeds, sitemaps, search...)", async () => {
    fetchMock.mockResolvedValue(gatedBody());

    await expect(read()).resolves.toBeNull();
  });

  it("keeps a plain 401 a generic error", async () => {
    fetchMock.mockResolvedValue(new Response("{}", { status: 401 }));

    const error = await read(true).catch((e: unknown) => e);

    expect(error).toBeInstanceOf(Error);
    expect(error).not.toBeInstanceOf(AccessRequiredError);
  });

  it("keeps the anonymous, cached public path: no session header, revalidate and tags", async () => {
    fetchMock.mockResolvedValue(new Response("null", { status: 404 }));

    await expect(read(true)).resolves.toBeNull();

    const init = fetchMock.mock.calls[0][1] as RequestInit & { next?: { revalidate?: number; tags?: string[] } };
    expect(new Headers(init.headers).has("authorization")).toBe(false);
    expect(init.cache).toBeUndefined();
    expect(init.next?.revalidate).toBeGreaterThan(0);
    expect(init.next?.tags?.length).toBeGreaterThan(0);
  });
});

describe("getPublicUserFollowers", () => {
  it("maps the usernames of a public list", async () => {
    fetchMock.mockResolvedValue(new Response(JSON.stringify([{ username: "bar" }, { username: "baz" }]), { status: 200 }));

    await expect(getPublicUserFollowers("foo")).resolves.toEqual({ private: false, usernames: ["bar", "baz"] });
  });

  it("reports a private list on 403 with code follow_lists_private, without an error", async () => {
    fetchMock.mockResolvedValue(
      new Response(JSON.stringify({ detail: "Liste private.", code: "follow_lists_private" }), { status: 403 })
    );

    await expect(getPublicUserFollowers("foo")).resolves.toEqual({ private: true, usernames: [] });
  });

  it("returns an empty public list on any other 403", async () => {
    fetchMock.mockResolvedValue(new Response(JSON.stringify({ detail: "Vietato." }), { status: 403 }));

    await expect(getPublicUserFollowers("foo")).resolves.toEqual({ private: false, usernames: [] });
  });
});

