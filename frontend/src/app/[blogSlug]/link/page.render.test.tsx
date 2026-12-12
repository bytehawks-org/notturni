import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
  getLocale: () => Promise.resolve("it"),
}));
vi.mock("@/components/blog/BlogPageShell", () => ({ BlogPageShell: ({ children }: { children: React.ReactNode }) => <>{children}</> }));
vi.mock("@/components/blog/PostHeaderActions", () => ({ BlogHeaderActions: () => null }));
vi.mock("@/components/shell/BlogHeader", () => ({ BlogHeader: () => null }));
vi.mock("@/lib/blog-links", () => ({
  currentBlogLinks: vi.fn(async () => ({ basePath: "", homeHref: "/", fromPermalink: (p: string) => p })),
}));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPrimaryBlogSlug: vi.fn(async () => null),
  getPublicBlog: vi.fn(async () => ({ title: "Diario", default_locale: "it", is_suspended: false, is_paused: false })),
  getPublicBlogConfig: vi.fn(async () => ({})),
  getPublicPublications: vi.fn(async () => []),
  getBlogLinksBibliographyPage: vi.fn(),
}));

import LinksPage from "@/app/[blogSlug]/link/page";
import { getBlogLinksBibliographyPage } from "@/lib/server-api";
import { linksPage } from "@/test/archive-server";

const citation = { permalink: "/p/uno", idx: 1, post_title: "Primo post", locale: "it", used_at: "2026-01-05T00:00:00Z" };
const item = (url: string, link_text: string) => ({ url, link_text, citations: [citation] });

const render = async (entries: unknown[], searchParams: Record<string, string> = {}) => {
  vi.mocked(getBlogLinksBibliographyPage).mockImplementation(async (_slug, q) => linksPage(entries as never, q) as never);
  return renderToStaticMarkup(await LinksPage({ params: Promise.resolve({ blogSlug: "diario" }), searchParams: Promise.resolve(searchParams) }));
};

describe("link page render", () => {
  it("groups links by domain and shows link text and citing post", async () => {
    const html = await render([
      item("https://www.example.com/a", "Articolo A"),
      item("https://example.com/b", "Articolo B"),
      item("https://example.org/c", "Pagina C"),
    ]);
    expect(html.match(/<h2[^>]*>example\.com<\/h2>/g)).toHaveLength(1);
    expect(html).toContain("Articolo A");
    expect(html).toContain("Primo post");
  });

  it("renders the empty state without entries", async () => {
    const html = await render([]);
    expect(html).toContain("empty");
    expect(html).not.toContain("<section");
  });
});

describe("link page domain index", () => {
  it("links every index anchor to a domain section", async () => {
    const html = await render([item("https://example.com/a", "Articolo A"), item("https://example.org/c", "Pagina C")]);
    for (const id of ["site-1", "site-2"]) {
      expect(html).toContain(`href="#${id}"`);
      expect(html).toContain(`id="${id}"`);
    }
  });
});

describe("link page search and pagination", () => {
  it("filters links by search text", async () => {
    const html = await render([item("https://example.com/a", "Articolo sulla luna"), item("https://example.org/b", "Ricetta")], { q: "luna" });
    expect(html).toContain("Articolo sulla luna");
    expect(html).not.toContain("Ricetta");
  });

  it("uses the filtered empty message when nothing matches", async () => {
    const html = await render([item("https://example.com/a", "Articolo")], { q: "zzz" });
    expect(html).toContain("emptyFiltered");
    expect(html).not.toContain("<section");
  });

  it("paginates the entries across pages", async () => {
    const many = Array.from({ length: 25 }, (_, i) => item(`https://example.com/p${i + 1}`, `Link ${i + 1}`));
    const page1 = await render(many, {});
    expect(page1).toContain("Link 1<");
    expect(page1).not.toContain("Link 25<");
    const page2 = await render(many, { page: "2" });
    expect(page2).toContain("pageStatus");
    expect(page2).not.toContain("Link 1<");
  });
});
