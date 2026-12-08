import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
  getLocale: () => Promise.resolve("en"),
}));
vi.mock("@/lib/shiki-highlighter", () => ({
  ensureLanguagesLoaded: async () => ({}),
  highlightCode: (_h: unknown, code: string) => `<pre><code>${code}</code></pre>`,
}));
vi.mock("@/components/FillImage", () => ({ FillImage: () => <span /> }));
vi.mock("@/components/FeedPostCard", () => ({ FeedPostCard: () => <article /> }));
vi.mock("@/components/blog/PublicPostView", () => ({
  PostSubtitle: ({ text }: { text?: string | null }) => (text ? <p>{text}</p> : null),
}));
vi.mock("@/components/blog/SensitiveImage", () => ({
  SensitiveImage: ({ src }: { src: string }) => <span data-cover={src} />,
}));

import { LatestPostsWidget, StreamView } from "@/components/blog/HomeViews";
import type { Post } from "@/lib/types";

const makePost = (id: string, overrides: Partial<Post> = {}) =>
  ({
    id,
    title: `Title ${id}`,
    subtitle: `Sub ${id}`,
    content: `## Intro\n\nBody ${id} [1](#nota-1)`,
    notes: [{ idx: 1, content: "note" }],
    tags: [],
    author_display_name: "Ada",
    permalink: `/notturni/${id}`,
    published_at: "2026-03-10T10:00:00Z",
    created_at: "2026-03-01T10:00:00Z",
    cover_image_url: null,
    mentions_enabled: true,
    ...overrides,
  }) as unknown as Post;

const resolve = (p: string) => p;

describe("StreamView", () => {
  it("renders every given post in full with unique ids", async () => {
    const posts = [makePost("a"), makePost("b"), makePost("c")];
    const html = renderToStaticMarkup(await StreamView({ posts, resolvePermalink: resolve, basePath: "/notturni" }));
    expect(html.match(/data-testid="stream-article"/g)).toHaveLength(3);
    expect(html).toContain("Body a");
    expect(html).toContain("Body c");
    expect(html).toContain('href="/notturni/a"');
    expect(html).toContain('href="/notturni/archivio"');
    const ids = [...html.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]);
    expect(ids.length).toBeGreaterThan(0);
    expect(new Set(ids).size).toBe(ids.length);
  });
});

describe("LatestPostsWidget", () => {
  it("lists title links and is hidden when empty", async () => {
    const html = renderToStaticMarkup(await LatestPostsWidget({ posts: [makePost("x"), makePost("y")], resolvePermalink: resolve }));
    expect(html).toContain("Title x");
    expect(html).toContain('href="/notturni/y"');
    expect(await LatestPostsWidget({ posts: [], resolvePermalink: resolve })).toBeNull();
  });
});
