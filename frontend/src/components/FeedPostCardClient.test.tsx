import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { FeedPostCardClient } from "@/components/FeedPostCardClient";
import type { Post } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({ primary: null as string | null }));

vi.mock("@/lib/api", () => ({
  api: { config: { get: () => Promise.resolve({ primary_blog_slug: h.primary }) } },
}));

// Synthetic post: only the fields the card reads.
const post = {
  id: "00000000-0000-0000-0000-000000000002",
  title: "Titolo client",
  slug: "prova-client",
  permalink: "/notturni/prova-client",
  blog_slug: "notturni",
  author_display_name: "Autore Test",
  author_avatar_url: null,
  published_at: null,
  content: "Testo di prova.",
  category: null,
  notes: [],
  tags: [],
  cover_image_url: null,
  cover_image_is_sensitive: false,
} as unknown as Post;

beforeEach(() => {
  vi.stubEnv("NOCT_DEPLOYMENT_MODE", "solo");
});

describe("FeedPostCardClient links in solo mode", () => {
  it("the primary blog links to the root and the post to /post/{slug}", async () => {
    h.primary = "notturni";
    renderWithIntl(<FeedPostCardClient post={post} blogTitle="Blog di prova" />);
    await waitFor(() => expect(screen.getByRole("link", { name: "Blog di prova" })).toHaveAttribute("href", "/"));
    expect(screen.getByRole("link", { name: "Titolo client" })).toHaveAttribute("href", "/post/prova-client");
  });
});

// Placed last: usePrimaryBlogSlug caches its request at module level, so this test must not run first.
describe("FeedPostCardClient with optional modules disabled", () => {
  it("renders when the notes module is off: the backend omits `notes` and `category`", () => {
    // Synthetic payload as the API sends it when `notes` and `taxonomy` are disabled.
    const withoutModules: Record<string, unknown> = { ...post };
    delete withoutModules.notes;
    delete withoutModules.category;
    renderWithIntl(<FeedPostCardClient post={withoutModules as unknown as Post} blogTitle="Blog di prova" />);
    expect(screen.getByRole("link", { name: "Titolo client" })).toBeInTheDocument();
  });
});

describe("FeedPostCardClient subtitle", () => {
  it("renders the subtitle in italic under the title when present", () => {
    renderWithIntl(<FeedPostCardClient post={{ ...post, subtitle: "Sottotitolo client" } as unknown as Post} blogTitle="Blog di prova" />);
    const text = screen.getByText("Sottotitolo client");
    expect(text.tagName).toBe("P");
    expect(text).toHaveClass("italic");
  });

  it.each([null, ""])("does not render a subtitle when it is %j", (subtitle) => {
    renderWithIntl(<FeedPostCardClient post={{ ...post, subtitle } as unknown as Post} blogTitle="Blog di prova" />);
    expect(document.querySelector("p.italic")).toBeNull();
  });
});
