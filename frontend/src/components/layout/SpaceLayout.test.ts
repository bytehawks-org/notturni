import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));

import { blockPosts } from "@/components/layout/SpaceLayout";
import type { Post } from "@/lib/types";

const post = (id: string, tags: string[], category?: string) =>
  ({ id, tags, category: category ? { id: category, slug: category, name: category } : null }) as unknown as Post;

const posts = [post("1", ["Libri"], "viaggi"), post("2", ["cinema"]), post("3", ["libri"], "cucina"), post("4", [], "viaggi")];

describe("posts block of a Space layout", () => {
  it("filters by fixed tag (case-insensitive) and category, then cuts at the limit", () => {
    expect(blockPosts({ id: "p", type: "posts", tag: "libri" }, posts, {}).map((p) => p.id)).toEqual(["1", "3"]);
    expect(blockPosts({ id: "p", type: "posts", category: "viaggi", limit: 1 }, posts, {}).map((p) => p.id)).toEqual(["1"]);
  });

  it("follows the page category only when filterable", () => {
    expect(blockPosts({ id: "p", type: "posts" }, posts, { category: "cucina" }).map((p) => p.id)).toEqual(["1", "2", "3", "4"]);
    expect(blockPosts({ id: "p", type: "posts", filterable: true }, posts, { category: "cucina" }).map((p) => p.id)).toEqual(["3"]);
  });
});
