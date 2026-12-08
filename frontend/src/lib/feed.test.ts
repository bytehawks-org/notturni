import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));

import { postSummary, postToFeedItem } from "@/lib/feed";
import type { Post } from "@/lib/types";

// Synthetic post: only the fields the helpers read.
const base = {
  id: "00000000-0000-0000-0000-000000000003",
  title: "Titolo di prova",
  permalink: "/notturni/prova",
  blog_slug: "notturni",
  author_display_name: "Autore Test",
  published_at: null,
  content: "Corpo di prova del post.",
} as unknown as Post;

describe("postSummary", () => {
  it("uses the subtitle when present", () => {
    expect(postSummary({ ...base, subtitle: "Sottotitolo" })).toBe("Sottotitolo");
  });

  it("trims the subtitle", () => {
    expect(postSummary({ ...base, subtitle: "  Sottotitolo  " })).toBe("Sottotitolo");
  });

  it.each([null, "", "   "])("falls back to the excerpt when the subtitle is %j", (subtitle) => {
    expect(postSummary({ ...base, subtitle })).toBe("Corpo di prova del post.");
  });
});

describe("postToFeedItem", () => {
  it("uses the subtitle as description", () => {
    expect(postToFeedItem({ ...base, subtitle: "Sottotitolo" }).description).toBe("Sottotitolo");
  });

  it("falls back to the excerpt when the subtitle is null or blank", () => {
    expect(postToFeedItem({ ...base, subtitle: null }).description).toBe("Corpo di prova del post.");
    expect(postToFeedItem({ ...base, subtitle: " " }).description).toBe("Corpo di prova del post.");
  });
});
