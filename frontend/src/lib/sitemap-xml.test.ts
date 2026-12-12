import { describe, expect, it } from "vitest";

import { portalUrl, urlsetXml } from "@/lib/sitemap-xml";

describe("portal URLs with Space personal domains", () => {
  const domains = new Map([["foo", "foo.example.org"]]);

  it("moves the paths of a Space with a domain there, without the slug", () => {
    expect(portalUrl("/foo/post-1", "https://example.com", domains)).toBe("https://foo.example.org/post-1");
    expect(portalUrl("/foo", "https://example.com", domains)).toBe("https://foo.example.org/");
    expect(portalUrl("/foobar/x", "https://example.com", domains)).toBe("https://example.com/foobar/x");
    expect(portalUrl("/", "https://example.com", domains)).toBe("https://example.com/");
    expect(portalUrl("/foo/x", "https://example.com")).toBe("https://example.com/foo/x");
  });

  it("applies to entries and their translations", () => {
    const xml = urlsetXml(
      [{ path: "/foo/a", updated_at: null, alternates: [{ locale: "en", path: "/foo/a-en" }] }],
      "https://example.com",
      domains,
    );
    expect(xml).toContain("<loc>https://foo.example.org/a</loc>");
    expect(xml).toContain('href="https://foo.example.org/a-en"');
  });
});
