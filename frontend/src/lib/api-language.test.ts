import { afterEach, describe, expect, it, vi } from "vitest";

import { api } from "@/lib/api";

afterEach(() => {
  vi.unstubAllGlobals();
  document.documentElement.lang = "";
});

function stubFetch() {
  const fetchMock = vi.fn<typeof fetch>(async () => new Response("{}", { status: 200 }));
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

describe("api client language", () => {
  it("sends the UI language as Accept-Language", async () => {
    const fetchMock = stubFetch();
    document.documentElement.lang = "en";

    await api.blogs.get("foo");

    const sent = new Headers(fetchMock.mock.calls[0][1]?.headers);
    expect(sent.get("accept-language")).toBe("en");
  });

  it("sends no Accept-Language when the document has no language", async () => {
    const fetchMock = stubFetch();

    await api.blogs.get("foo");

    const sent = new Headers(fetchMock.mock.calls[0][1]?.headers);
    expect(sent.has("accept-language")).toBe(false);
  });
});
