import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next/navigation", () => ({
  notFound: () => {
    throw new Error("NEXT_NOT_FOUND");
  },
}));
vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
  getLocale: () => Promise.resolve("it"),
}));
vi.mock("@/lib/markdown", () => ({
  excerpt: () => "",
  renderPost: vi.fn(async () => ({ html: "", headings: [] })),
}));
vi.mock("@/lib/blog-path", () => ({
  blogLinks: () => Promise.resolve({ basePath: "/diario", homeHref: "/diario", fromPermalink: (p: string) => p }),
}));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPostPreview: vi.fn(),
  getPrimaryBlogSlug: vi.fn(async () => null),
  getPublicPostByPermalink: vi.fn(),
  getPublicBlog: vi.fn(async () => null),
  getPublicBlogConfig: vi.fn(async () => ({})),
  getPublicPostTranslations: vi.fn(async () => []),
  getPublicPublication: vi.fn(async () => null),
  getPublicPublications: vi.fn(async () => []),
  getPublicBacklinks: vi.fn(async () => []),
  getPublicOutline: vi.fn(async () => []),
  getPublicVersions: vi.fn(async () => []),
}));

import { CommentsSection } from "@/components/CommentsSection";
import { PostActions } from "@/components/blog/PostActions";
import { PreviewBanner, PublicPostView } from "@/components/blog/PublicPostView";
import { ReadBeacon } from "@/components/blog/ReadBeacon";
import { getPostPreview, getPublicBlog, getPublicPostByPermalink } from "@/lib/server-api";

const draft = {
  id: "p1",
  blog_slug: "diario",
  slug: "bozza",
  permalink: "/diario/bozza",
  status: "draft",
  title: "Bozza",
  content: "testo",
  locale: "it",
  author_display_name: "Autore",
  published_at: null,
  cover_image_url: null,
  cover_image_is_sensitive: false,
  effective_search_indexing_enabled: true,
  effective_comments_mode: "open",
  mentions_enabled: false,
  locked: false,
  notes: [],
  tags: [],
  publication: null,
};

/** Every element type in the tree returned by the async server component. */
function types(node: unknown, out: unknown[] = []): unknown[] {
  if (Array.isArray(node)) {
    node.forEach((child) => types(child, out));
    return out;
  }
  if (!node || typeof node !== "object") return out;
  const el = node as { type?: unknown; props?: Record<string, unknown> };
  out.push(el.type);
  for (const value of Object.values(el.props ?? {})) types(value, out);
  return out;
}

describe("PublicPostView preview", () => {
  it("an invalid or expired token is a 404, and the permalink is never read", async () => {
    vi.mocked(getPostPreview).mockResolvedValueOnce(null);
    await expect(
      PublicPostView({ params: Promise.resolve({ blogSlug: "", postSlug: "" }), previewToken: "x" }),
    ).rejects.toThrow("NEXT_NOT_FOUND");
    expect(getPublicPostByPermalink).not.toHaveBeenCalled();
  });

  it("shows the draft with the banner, without comments, sharing and read counts", async () => {
    vi.mocked(getPostPreview).mockResolvedValueOnce(draft as never);
    const element = await PublicPostView({ params: Promise.resolve({ blogSlug: "", postSlug: "" }), previewToken: "tok" });
    expect(getPostPreview).toHaveBeenCalledWith("tok");
    // the Space comes from the post; a members-only Space must not turn the preview into the login gate
    expect(getPublicBlog).toHaveBeenCalledWith("diario", { gate: false });
    const found = types(element);
    expect(found).toContain(PreviewBanner);
    expect(found).not.toContain(CommentsSection);
    expect(found).not.toContain(ReadBeacon);
    expect(found).not.toContain(PostActions);
  });
});

describe("PreviewBanner", () => {
  it("tells the status and that readers do not see the post yet", async () => {
    render(await PreviewBanner({ post: { status: "pending_review", published_at: null } }));
    expect(screen.getByRole("status").textContent).toBe("title · review · notPublic");
  });

  it("a scheduled post is not public yet either", async () => {
    render(await PreviewBanner({ post: { status: "published", published_at: "2999-01-01T00:00:00Z" } }));
    expect(screen.getByRole("status").textContent).toBe("title · scheduled · notPublic");
  });
});
