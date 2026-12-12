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
  getBlogBibliographyPage: vi.fn(),
}));

import BibliographyPage from "@/app/[blogSlug]/bibliografia/page";
import { getBlogBibliographyPage } from "@/lib/server-api";
import { bibliographyPage } from "@/test/archive-server";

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
  vi.mocked(getBlogBibliographyPage).mockImplementation(async (_slug, q) => bibliographyPage(entries as never, q) as never);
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

describe("bibliografia page search and pagination", () => {
  const many = Array.from({ length: 25 }, (_, i) => ({ ...entry(`Nota numero ${i + 1}`), title: `Titolo ${i + 1}` }));

  it("keeps the numbering across pages", async () => {
    const html = await render(many, { q: "", year: "", month: "", page: "2" } as never);
    expect(html).toContain("21");
    expect(html).toContain("25");
    expect(html).not.toContain("Titolo 1<");
    expect(html).toContain("pageStatus");
  });

  it("shows the search and filter form with the kind kept as hidden field", async () => {
    const html = await render([entry("Prima nota")], { kind: "book" });
    expect(html).toContain('method="get"');
    expect(html).toContain('name="q"');
    expect(html).toContain('name="kind" value="book"');
  });

  it("filters by search text", async () => {
    const html = await render([{ ...entry("Testo sul mare"), title: "Mare" }, { ...entry("Altro"), title: "Monti" }], { q: "mare" } as never);
    expect(html).toContain("Mare");
    expect(html).not.toContain("Monti");
  });

  it("uses the filtered empty message when a search matches nothing", async () => {
    const html = await render([entry("Prima nota")], { q: "inesistente" } as never);
    expect(html).toContain("emptyFiltered");
    expect(html).not.toContain("<ol");
  });
});

describe("bibliografia collapsible filters", () => {
  it("renders the filter disclosure closed by default", async () => {
    const html = await render([entry("Prima nota")]);
    expect(html).toMatch(/<details(?![^>]*\sopen)[^>]*>/);
    expect(html).toContain('name="q"');
  });

  it("opens the filter disclosure when a non-default kind is set", async () => {
    const html = await render([entry("Prima nota")], { kind: "book" });
    expect(html).toMatch(/<details[^>]*\sopen[^>]*>/);
  });
});
