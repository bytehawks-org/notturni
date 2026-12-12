import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/site", () => ({
  siteUrl: () => "https://example.com",
  spaceHref: (slug: string, suffix: string) => `/${slug}${suffix}`,
}));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPrimaryBlogSlug: vi.fn(async () => null),
  getPublicBlog: vi.fn(),
  getSpaceSitemap: vi.fn(async () => ({
    entries: [
      { path: "/diario", updated_at: null, alternates: [] },
      { path: "/diario/bibliografia", updated_at: null, alternates: [] },
      { path: "/diario/media", updated_at: null, alternates: [] },
      { path: "/diario/link", updated_at: null, alternates: [] },
    ],
  })),
}));

import { GET } from "@/app/[blogSlug]/sitemap.xml/route";
import { getPublicBlog } from "@/lib/server-api";

// Synthetic blog data only.
const call = () => GET(new Request("https://example.com/diario/sitemap.xml"), { params: Promise.resolve({ blogSlug: "diario" }) });

describe("space sitemap section entries", () => {
  it("omits the URLs of disabled sections", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue({
      public_map_enabled: false,
      public_bibliography_enabled: false,
      public_media_enabled: true,
      public_links_enabled: false,
    } as never);
    const xml = await (await call()).text();
    expect(xml).toContain("/diario</loc>");
    expect(xml).toContain("/diario/media</loc>");
    expect(xml).not.toContain("/diario/bibliografia");
    expect(xml).not.toContain("/diario/link");
  });
});
