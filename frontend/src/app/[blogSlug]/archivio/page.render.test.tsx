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
  currentBlogLinks: vi.fn(async () => ({ basePath: "/diario", homeHref: "/diario", fromPermalink: (p: string) => p })),
}));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPrimaryBlogSlug: vi.fn(async () => null),
  getPublicBlog: vi.fn(async () => ({ title: "Diario", subtitle: null, default_locale: "it", is_suspended: false, is_paused: false, public_map_enabled: false, public_bibliography_enabled: false, public_media_enabled: false, public_links_enabled: false })),
  getPublicBlogConfig: vi.fn(async () => ({})),
  getPublicPublications: vi.fn(async () => []),
  getPublicBlogPosts: vi.fn(),
}));

import ArchivePage from "@/app/[blogSlug]/archivio/page";
import { getPublicBlogPosts } from "@/lib/server-api";

/** Synthetic post: only the fields the page reads. */
const post = (id: number, title: string, published_at: string | null, extra: Partial<{ subtitle: string; content: string; tags: string[] }> = {}) => ({
  id: `p${id}`,
  title,
  subtitle: extra.subtitle ?? null,
  content: extra.content ?? "Testo di prova",
  tags: extra.tags ?? [],
  published_at,
  permalink: `/diario/post-${id}`,
  category: null,
});

const render = async (posts: unknown[], searchParams: Record<string, string> = {}) => {
  vi.mocked(getPublicBlogPosts).mockResolvedValue(posts as never);
  return renderToStaticMarkup(await ArchivePage({ params: Promise.resolve({ blogSlug: "diario" }), searchParams: Promise.resolve(searchParams) }));
};

const titles = (html: string) => [...html.matchAll(/href="\/diario\/post-\d+"[^>]*>([^<]*)</g)].map((m) => m[1]);

const sample = [
  post(1, "Gennaio uno", "2025-01-10T10:00:00Z", { tags: ["viaggi"] }),
  post(2, "Marzo due", "2025-03-05T10:00:00Z", { subtitle: "Sottotitolo unico" }),
  post(3, "Gennaio tre", "2026-01-20T10:00:00Z", { content: "Parola segreta nel corpo" }),
  post(4, "Bozza senza data", null),
];

describe("archive page render", () => {
  it("lists dated posts newest first and skips posts without a date", async () => {
    const html = await render(sample);
    expect(titles(html)).toEqual(["Gennaio tre", "Marzo due", "Gennaio uno"]);
  });

  it("searches title, subtitle, tags and content, case and accent insensitive", async () => {
    expect(titles(await render(sample, { q: "SOTTOTITOLO" }))).toEqual(["Marzo due"]);
    expect(titles(await render(sample, { q: "viaggi" }))).toEqual(["Gennaio uno"]);
    expect(titles(await render(sample, { q: "segreta" }))).toEqual(["Gennaio tre"]);
  });

  it("filters by year and month", async () => {
    expect(titles(await render(sample, { year: "2025" }))).toEqual(["Marzo due", "Gennaio uno"]);
    expect(titles(await render(sample, { year: "2025", month: "1" }))).toEqual(["Gennaio uno"]);
    expect(titles(await render(sample, { month: "1" }))).toEqual(["Gennaio tre", "Gennaio uno"]);
  });

  it("combines text and period filters", async () => {
    expect(titles(await render(sample, { q: "gennaio", year: "2026" }))).toEqual(["Gennaio tre"]);
  });

  it("renders the empty state without posts", async () => {
    const html = await render([]);
    expect(html).toContain("empty");
    expect(titles(html)).toEqual([]);
  });

  it("renders the filtered empty state when no post matches", async () => {
    const html = await render(sample, { q: "inesistente" });
    expect(html).toContain("emptyFiltered");
  });

  it("paginates and keeps the filters in the pager links", async () => {
    const many = Array.from({ length: 25 }, (_, i) => post(100 + i, `Post ${i}`, `2025-02-${String((i % 28) + 1).padStart(2, "0")}T10:00:00Z`));
    const first = await render(many);
    expect(titles(first)).toHaveLength(20);
    expect(first).toContain('href="/diario/archivio?page=2"');
    const second = await render(many, { page: "2" });
    expect(titles(second)).toHaveLength(5);
    const filtered = await render(many, { year: "2025", page: "2" });
    expect(filtered).toContain('href="/diario/archivio?year=2025"');
  });
});
