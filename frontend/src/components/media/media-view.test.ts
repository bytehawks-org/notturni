import { describe, expect, it } from "vitest";

import {
  type ManagerMedia,
  applyMediaQuery,
  groupIdsByBlog,
  isLocked,
  markdownOf,
  selectableIds,
} from "@/components/media/media-view";

const base = (id: string, over: Partial<ManagerMedia> = {}): ManagerMedia => ({
  id,
  url: `https://example.com/files/${id}.png`,
  content_type: "image/png",
  size_bytes: 1024,
  alt_text: `alt-${id}`,
  title: "",
  caption: null,
  categories: [],
  is_sensitive: false,
  uploader_username: "foo",
  created_at: "2026-01-01T00:00:00Z",
  used_in: [],
  blog_slug: "foo",
  blog_title: "Foo",
  ...over,
});

const usage = { kind: "post" as const, title: "Post", link: "/x", post_id: "p1", post_slug: "x", post_title: "Post", permalink: "/x" };

const a = base("a", { created_at: "2026-01-03T00:00:00Z", size_bytes: 100, alt_text: "" });
const b = base("b", { created_at: "2026-01-01T00:00:00Z", size_bytes: 900, used_in: [usage] });
const c = base("c", { created_at: "2026-01-02T00:00:00Z", size_bytes: 500, is_sensitive: true, title: "Sunset" });
const d = base("d", { blog_slug: "bar", blog_title: "Bar", created_at: "2026-01-04T00:00:00Z", size_bytes: 300 });
const items = [a, b, c, d];

const query = { search: "", filter: "all" as const, blogSlug: null, sort: "date-desc" as const };

describe("applyMediaQuery", () => {
  it("sorts by date, newest first by default", () => {
    expect(applyMediaQuery(items, query).map((m) => m.id)).toEqual(["d", "a", "c", "b"]);
  });

  it("sorts by size and by oldest date", () => {
    expect(applyMediaQuery(items, { ...query, sort: "size-desc" }).map((m) => m.id)).toEqual(["b", "c", "d", "a"]);
    expect(applyMediaQuery(items, { ...query, sort: "size-asc" }).map((m) => m.id)).toEqual(["a", "d", "c", "b"]);
    expect(applyMediaQuery(items, { ...query, sort: "date-asc" }).map((m) => m.id)).toEqual(["b", "c", "a", "d"]);
  });

  it("filters unused, without alt and sensitive media", () => {
    expect(applyMediaQuery(items, { ...query, filter: "unused" }).map((m) => m.id)).toEqual(["d", "a", "c"]);
    expect(applyMediaQuery(items, { ...query, filter: "no-alt" }).map((m) => m.id)).toEqual(["a"]);
    expect(applyMediaQuery(items, { ...query, filter: "sensitive" }).map((m) => m.id)).toEqual(["c"]);
  });

  it("filters by blog", () => {
    expect(applyMediaQuery(items, { ...query, blogSlug: "bar" }).map((m) => m.id)).toEqual(["d"]);
  });

  it("searches title, alt text and file name, ignoring case", () => {
    expect(applyMediaQuery(items, { ...query, search: "SUNSET" }).map((m) => m.id)).toEqual(["c"]);
    expect(applyMediaQuery(items, { ...query, search: "alt-d" }).map((m) => m.id)).toEqual(["d"]);
    expect(applyMediaQuery(items, { ...query, search: "b.png" }).map((m) => m.id)).toEqual(["b"]);
    expect(applyMediaQuery(items, { ...query, search: "   " })).toHaveLength(4);
  });

  it("does not change the input array", () => {
    const copy = [...items];
    applyMediaQuery(items, { ...query, sort: "size-asc" });
    expect(items).toEqual(copy);
  });
});

describe("locked media", () => {
  it("is locked while any reference exists", () => {
    expect(isLocked(b)).toBe(true);
    expect(isLocked(a)).toBe(false);
  });

  it("is never selectable, even in a writable blog", () => {
    expect(selectableIds(items, new Set(["foo", "bar"]))).toEqual(["a", "c", "d"]);
  });

  it("is not selectable in a blog the viewer cannot write to", () => {
    expect(selectableIds(items, new Set(["foo"]))).toEqual(["a", "c"]);
  });
});

describe("groupIdsByBlog", () => {
  it("groups the selected ids by blog, in item order", () => {
    const groups = groupIdsByBlog(items, new Set(["a", "d", "c"]));
    expect([...groups.entries()]).toEqual([
      ["foo", ["a", "c"]],
      ["bar", ["d"]],
    ]);
  });
});

describe("markdownOf", () => {
  it("builds an image snippet and escapes brackets in the alt text", () => {
    expect(markdownOf({ url: "https://example.com/a.png", alt_text: "a [b]" })).toBe("![a \\[b\\]](https://example.com/a.png)");
  });
});
