import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
}));
vi.mock("next/navigation", () => ({
  notFound: () => {
    throw new Error("NEXT_NOT_FOUND");
  },
}));
vi.mock("@/lib/metadata", () => ({ withSiteOpenGraph: vi.fn(async () => undefined) }));
vi.mock("@/components/blog/BlogPageShell", () => ({ BlogPageShell: ({ children }: { children: React.ReactNode }) => <>{children}</> }));
vi.mock("@/components/blog/PostHeaderActions", () => ({ BlogHeaderActions: () => null }));
vi.mock("@/components/shell/BlogHeader", () => ({ BlogHeader: () => null }));
vi.mock("@/components/graph/PublicMapGraph", () => ({ PublicMapGraph: () => <div data-testid="map" /> }));
vi.mock("@/lib/blog-links", () => ({
  currentBlogLinks: vi.fn(async () => ({ basePath: "/diario", homeHref: "/diario", fromPermalink: (p: string) => p })),
}));
const offModule = vi.hoisted(() => ({ name: "" }));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async (name: string) => name !== offModule.name), getActiveModules: vi.fn(async () => null),
  getPrimaryBlogSlug: vi.fn(async () => null),
  getPublicBlog: vi.fn(),
  getPublicBlogConfig: vi.fn(async () => ({})),
  getPublicBlogGraph: vi.fn(),
  getPublicPublications: vi.fn(async () => []),
}));

import MapPage from "@/app/[blogSlug]/mappa/page";
import { getPublicBlog, getPublicBlogGraph } from "@/lib/server-api";

const blog = (public_map_enabled: boolean) => ({
  title: "Diario",
  default_locale: "it",
  is_suspended: false,
  is_paused: false,
  search_indexing_enabled: true,
  public_map_enabled,
});
const graph = { scope: "space", nodes: [{ id: "b", type: "blog", label: "Diario" }], edges: [], truncated: false };
const render = () => MapPage({ params: Promise.resolve({ blogSlug: "diario" }) });

describe("public map page", () => {
  it("returns 404 when the graph module is off, even with the map enabled", async () => {
    offModule.name = "graph";
    vi.mocked(getPublicBlog).mockResolvedValue(blog(true) as never);
    await expect(render()).rejects.toThrow("NEXT_NOT_FOUND");
    offModule.name = "";
  });

  it("returns 404 when the owner has not enabled the map", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue(blog(false) as never);
    vi.mocked(getPublicBlogGraph).mockResolvedValue(null);
    await expect(render()).rejects.toThrow("NEXT_NOT_FOUND");
  });

  it("returns 404 when the blog does not exist", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue(null);
    vi.mocked(getPublicBlogGraph).mockResolvedValue(null);
    await expect(render()).rejects.toThrow("NEXT_NOT_FOUND");
  });

  it("renders the graph when the map is enabled", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue(blog(true) as never);
    vi.mocked(getPublicBlogGraph).mockResolvedValue(graph as never);
    const html = renderToStaticMarkup(await render());
    expect(html).toContain('data-testid="map"');
    expect(html).toContain("title");
  });
});
