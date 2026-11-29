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
vi.mock("@/lib/server-api", () => ({
  getPrimaryBlogSlug: vi.fn(async () => null),
  getPublicBlog: vi.fn(async () => ({ title: "Diario", default_locale: "it", is_suspended: false, is_paused: false })),
  getPublicBlogConfig: vi.fn(async () => ({})),
  getPublicPublications: vi.fn(async () => []),
  getBlogMediaBibliography: vi.fn(),
}));

import MediaPage from "@/app/[blogSlug]/media/page";
import { getBlogMediaBibliography } from "@/lib/server-api";

const citation = { permalink: "/p/uno", idx: 1, post_title: "Primo post", locale: "it", used_at: null };
const image = (url: string, alt_text: string, sensitive = false) => ({
  url,
  alt_text,
  categories: sensitive ? ["other"] : [],
  is_sensitive: false,
  citations: [citation],
});

const render = async (entries: unknown[], view?: string) => {
  vi.mocked(getBlogMediaBibliography).mockResolvedValue(entries as never);
  return renderToStaticMarkup(await MediaPage({ params: Promise.resolve({ blogSlug: "diario" }), searchParams: Promise.resolve({ view }) }));
};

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
