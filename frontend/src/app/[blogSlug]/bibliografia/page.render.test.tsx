import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({ getTranslations: () => Promise.resolve((key: string) => key) }));
vi.mock("@/components/blog/BlogPageShell", () => ({ BlogPageShell: ({ children }: { children: React.ReactNode }) => <>{children}</> }));
vi.mock("@/components/blog/PostHeaderActions", () => ({ BlogHeaderActions: () => null }));
vi.mock("@/components/shell/BlogHeader", () => ({ BlogHeader: () => null }));
vi.mock("@/lib/blog-links", () => ({
  currentBlogLinks: vi.fn(async () => ({ basePath: "", homeHref: "/", fromPermalink: (p: string) => p })),
}));
vi.mock("@/lib/server-api", () => ({
  getPrimaryBlogSlug: vi.fn(async () => null),
  getPublicBlog: vi.fn(async () => ({ title: "Diario", default_locale: "it", is_suspended: false, is_paused: false })),
  getPublicBlogConfig: vi.fn(async () => ({})),
  getPublicPublications: vi.fn(async () => []),
  getBlogBibliography: vi.fn(),
}));

import BibliographyPage from "@/app/[blogSlug]/bibliografia/page";
import { getBlogBibliography } from "@/lib/server-api";

const citation = { permalink: "/p/uno", idx: 1, post_title: "Primo post", locale: "it", used_at: null };
const entry = (content: string) => ({
  content,
  kind: "book",
  author: null,
  title: null,
  source: null,
  issued: null,
  page: null,
  isbn: null,
  doi: null,
  url: "https://example.com/very/long/path",
  citations: [citation],
});

const render = async (entries: unknown[], searchParams: { sort?: string; kind?: string } = {}) => {
  vi.mocked(getBlogBibliography).mockResolvedValue(entries as never);
  return renderToStaticMarkup(await BibliographyPage({ params: Promise.resolve({ blogSlug: "diario" }), searchParams: Promise.resolve(searchParams) }));
};

describe("bibliografia page render", () => {
  it("renders the numbered list with cited posts and the long URL", async () => {
    const html = await render([entry("Prima nota"), entry("Seconda nota")]);
    expect(html).toContain("<h1");
    expect(html).toContain("01");
    expect(html).toContain("02");
    expect(html).toContain("Primo post");
    expect(html).toContain("example.com/very/long/path");
  });

  it("renders the empty state without entries", async () => {
    const html = await render([]);
    expect(html).toContain("empty");
    expect(html).not.toContain("<ol");
  });
});

describe("bibliografia page hierarchy", () => {
  it("puts title and author before the note and the cited posts", async () => {
    const html = await render([{ ...entry("Testo della nota"), title: "Titolo fonte", author: "Autrice Prova" }]);
    const order = ["Titolo fonte", "Autrice Prova", "Testo della nota", "Primo post"].map((text) => html.indexOf(text));
    expect(order.every((position) => position >= 0)).toBe(true);
    expect(order).toEqual([...order].sort((a, b) => a - b));
  });

  it("shows the empty state when the filter matches nothing", async () => {
    const html = await render([entry("Prima nota")], { kind: "web" });
    expect(html).toContain("empty");
    expect(html).not.toContain("<ol");
  });
});
