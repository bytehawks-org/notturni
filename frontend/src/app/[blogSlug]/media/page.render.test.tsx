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
  getBlogMediaBibliographyPage: vi.fn(),
}));

import MediaPage from "@/app/[blogSlug]/media/page";
import { getBlogMediaBibliographyPage } from "@/lib/server-api";
import { mediaPage } from "@/test/archive-server";

const citation = { permalink: "/p/uno", idx: 1, post_title: "Primo post", locale: "it", used_at: null };
const image = (url: string, alt_text: string, sensitive = false) => ({
  url,
  alt_text,
  categories: sensitive ? ["other"] : [],
  is_sensitive: false,
  tags: [],
  inherited_tags: [],
  citations: [citation],
});

const render = async (entries: unknown[], view?: string, extra: Record<string, string> = {}) => {
  vi.mocked(getBlogMediaBibliographyPage).mockImplementation(async (_slug, q) => mediaPage(entries as never, q) as never);
  return renderToStaticMarkup(await MediaPage({ params: Promise.resolve({ blogSlug: "diario" }), searchParams: Promise.resolve({ view, ...extra }) }));
};

describe("media page usage date", () => {
  const dated = { ...image("https://example.com/d.webp", "Faro"), citations: [{ ...citation, used_at: "2026-03-05T10:00:00Z" }] };

  it("shows the usage date on every card in both views", async () => {
    for (const view of [undefined, "post"]) {
      const html = await render([dated], view);
      expect(html).toContain('dateTime="2026-03-05T10:00:00Z"');
    }
  });

  it("shows no date when the image has none", async () => {
    expect(await render([image("https://example.com/n.webp", "Bosco")])).not.toContain("<time");
  });
});

describe("media page search, tags and pagination", () => {
  const tagged = (url: string, alt_text: string, tags: string[], inherited_tags: string[] = []) => ({ ...image(url, alt_text), tags, inherited_tags });

  it("shows own and inherited tags as search links", async () => {
    const html = await render([tagged("https://example.com/a.webp", "Faro", ["mare"], ["estate"])]);
    expect(html).toContain("#mare");
    expect(html).toContain("#estate");
    expect(html).toContain("q=mare");
  });

  it("filters images by search text over tags and alt text", async () => {
    const html = await render([tagged("https://example.com/a.webp", "Faro", ["mare"]), tagged("https://example.com/b.webp", "Bosco", ["monti"])], undefined, { q: "mare" });
    expect(html).toContain("Faro");
    expect(html).not.toContain("Bosco");
  });

  it("uses the filtered empty message when nothing matches", async () => {
    const html = await render([image("https://example.com/a.webp", "Faro")], undefined, { q: "zzz" });
    expect(html).toContain("emptyFiltered");
    expect(html).not.toContain("<img");
  });

  it("paginates images in pages of 24", async () => {
    const many = Array.from({ length: 30 }, (_, i) => image(`https://example.com/i${i + 1}.webp`, `Immagine ${i + 1}`));
    const page2 = await render(many, undefined, { page: "2" });
    expect(page2).toContain("Immagine 25");
    expect(page2).not.toContain("Immagine 1<");
    expect(page2).toContain("pageStatus");
  });
});

describe("media page render", () => {
  it("renders a grid tile per image with its citing post", async () => {
    const html = await render([image("https://cdn.example.com/a.jpg", "Un gatto"), image("https://cdn.example.com/b.jpg", "Un cane")]);
    expect(html).toContain("Un gatto");
    expect(html).toContain("Un cane");
    expect(html).toContain("Primo post");
    expect(html).not.toContain("sensitive-image-wrapper");
  });

  it("wraps only sensitive images in the reveal wrapper", async () => {
    const html = await render([image("https://cdn.example.com/s.jpg", "Scena forte", true), image("https://cdn.example.com/a.jpg", "Un gatto")]);
    expect(html.match(/sensitive-image-wrapper/g)).toHaveLength(1);
    expect(html).toContain('type="checkbox"');
  });

  it("renders the empty state without entries", async () => {
    const html = await render([]);
    expect(html).toContain("empty");
  });
});

describe("media page captions", () => {
  it("shows the library title and caption under the image", async () => {
    const html = await render([{ ...image("https://cdn.example.com/a.jpg", "Un gatto"), title: "Gatto notturno", caption: "Sul tetto" }]);
    expect(html).toMatch(/<figcaption.*Gatto notturno.*Sul tetto.*Primo post.*<\/figcaption>/);
  });
});

describe("media page collapsible filters", () => {
  const entries = [image("https://example.com/a.webp", "Faro")];

  it("renders the filter disclosure closed without active filters", async () => {
    const html = await render(entries);
    expect(html).toMatch(/<details(?![^>]*\sopen)[^>]*>/);
    expect(html).toContain('name="q"');
  });

  it("opens the filter disclosure when a filter is active", async () => {
    const html = await render(entries, undefined, { q: "faro" });
    expect(html).toMatch(/<details[^>]*\sopen[^>]*>/);
  });
});
