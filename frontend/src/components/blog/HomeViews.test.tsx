import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
  getLocale: () => Promise.resolve("en"),
}));
vi.mock("@/components/FillImage", () => ({
  FillImage: ({ src, className }: { src: string; className?: string }) => <span data-src={src} className={className} />,
}));
vi.mock("@/components/FeedPostCard", () => ({
  FeedPostCard: ({ post, variant }: { post: { title: string }; variant: string }) => (
    <article data-testid="feed-card" data-variant={variant}>{post.title}</article>
  ),
}));

import { ArchiveWidget, FeaturedView, IndexView, ListView, MasonryView } from "@/components/blog/HomeViews";
import type { Post } from "@/lib/types";

const resolve = (permalink: string) => permalink;

const makePost = (id: string, overrides: Partial<Post> = {}) =>
  ({
    id,
    title: `Title ${id}`,
    subtitle: `Sub ${id}`,
    content: "Lorem ipsum dolor sit amet. ".repeat(20),
    permalink: `/notturni/${id}`,
    published_at: "2026-03-10T10:00:00Z",
    created_at: "2026-03-01T10:00:00Z",
    cover_image_url: null,
    cover_image_is_sensitive: false,
    tags: [],
    ...overrides,
  }) as unknown as Post;

beforeEach(() => {
  vi.stubEnv("NOCT_SITE_URL", "https://example.com");
});

describe("MasonryView", () => {
  it("renders CSS columns with one card per post and blurs only sensitive covers", async () => {
    const html = renderToStaticMarkup(
      await MasonryView({
        posts: [
          makePost("a", { cover_image_url: "https://example.com/a.png", cover_image_is_sensitive: true }),
          makePost("b", { cover_image_url: "https://example.com/b.png" }),
        ],
        resolvePermalink: resolve,
      }),
    );
    expect(html).toContain("columns-1");
    expect(html).toContain("xl:columns-3");
    expect(html.match(/break-inside-avoid/g)).toHaveLength(2);
    expect(html.match(/blur-md/g)).toHaveLength(1);
    expect(html).toContain("Sub a");
  });
});

describe("FeaturedView", () => {
  it("renders the first post large with a read link, and the rest as minimal cards", async () => {
    const html = renderToStaticMarkup(
      await FeaturedView({ posts: [makePost("lead"), makePost("two"), makePost("three")], resolvePermalink: resolve }),
    );
    expect(html).toContain("text-[30px]");
    expect(html).toContain("readMore");
    expect(html).toContain('data-variant="minimal"');
    expect(html.match(/data-testid="feed-card"/g)).toHaveLength(2);
  });
});

describe("IndexView", () => {
  it("groups the titles by year, newest year first, without excerpts", async () => {
    const html = renderToStaticMarkup(
      await IndexView({
        posts: [
          makePost("new", { published_at: "2026-02-01T00:00:00Z" }),
          makePost("old", { published_at: "2025-02-01T00:00:00Z" }),
        ],
        resolvePermalink: resolve,
      }),
    );
    expect(html.indexOf(">2026<")).toBeLessThan(html.indexOf(">2025<"));
    expect(html).toContain("Title new");
    expect(html).toContain("truncate");
    expect(html).not.toContain("Lorem ipsum");
  });
});

describe("ListView", () => {
  it("passes the card style to every feed card", async () => {
    const html = renderToStaticMarkup(await ListView({ posts: [makePost("a"), makePost("b")], resolvePermalink: resolve, variant: "minimal" }));
    expect(html.match(/data-variant="minimal"/g)).toHaveLength(2);
  });
});

describe("ArchiveWidget", () => {
  it("links years and the latest year's months to the archive page, plus the all-articles link", async () => {
    const html = renderToStaticMarkup(
      await ArchiveWidget({
        posts: [
          makePost("a", { published_at: "2026-03-10T00:00:00Z" }),
          makePost("b", { published_at: "2026-03-11T00:00:00Z" }),
          makePost("c", { published_at: "2025-01-02T00:00:00Z" }),
        ],
        basePath: "/notturni",
      }),
    );
    expect(html).toContain("/notturni/archivio?year=2026");
    expect(html).toContain("/notturni/archivio?year=2026&amp;month=3");
    expect(html).toContain("/notturni/archivio?year=2025");
    // only the latest year is expanded
    expect(html).not.toContain("year=2025&amp;month=1");
    expect(html).toContain("/notturni/archivio\"");
    expect(html).toContain("archiveAll");
  });
});
