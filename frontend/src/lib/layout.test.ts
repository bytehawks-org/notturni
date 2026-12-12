import { describe, expect, it } from "vitest";

import {
  allBlocks,
  cannotAdd,
  checkLayout,
  cloneBlock,
  defaultLayout,
  move,
  newBlock,
  pagesFor,
  postFilters,
  replaceBlock,
  typesFor,
  validUrl,
  type LayoutPage,
} from "@/lib/layout";
import type { PageLayout } from "@/lib/types";

const layout = (): PageLayout => ({
  main: [
    { id: "text-1", type: "text", markdown: "Ciao" },
    { id: "columns-1", type: "columns", columns: [[{ id: "image-1", type: "image", url: "/a.jpg" }], []] },
  ],
  aside: [{ id: "divider-1", type: "divider" }],
});

describe("layout model", () => {
  it("offers the types of each owner and place", () => {
    const space = typesFor("space", "main").map((t) => t.type);
    expect(space).toContain("identity");
    expect(space).not.toContain("feed");
    const platform = typesFor("platform", "aside").map((t) => t.type);
    expect(platform).toContain("blogs");
    expect(platform).not.toContain("feed");
    expect(platform).not.toContain("columns");
  });

  it("creates blocks with unique ids and default options", () => {
    const l = layout();
    const b = newBlock(l, "text");
    expect(b).toEqual({ id: "text-2", type: "text", markdown: "" });
    const c = newBlock(l, "columns");
    c.columns![0].push({ id: "x", type: "divider" });
    expect(newBlock(l, "columns").columns).toEqual([[], []]);
  });

  it("refuses blocks in the wrong place or over the limits", () => {
    const l = layout();
    expect(cannotAdd(l, "columns", "aside")).toBe("place");
    expect(cannotAdd(l, "columns", "main", l.main[1].columns![0])).toBe("place");
    expect(cannotAdd(l, "divider", "main", l.main[1].columns![0])).toBeNull();
    expect(cannotAdd({ main: [{ id: "f", type: "feed" }], aside: [] }, "feed", "main")).toBe("single");
    const full: PageLayout = { main: Array.from({ length: 30 }, (_, i) => ({ id: `d${i}`, type: "divider" })), aside: [] };
    expect(cannotAdd(full, "divider", "main")).toBe("region");
    expect(cannotAdd(full, "divider", "aside")).toBeNull();
  });

  it("moves, replaces, removes and clones blocks", () => {
    expect(move(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    expect(move(["a", "b", "c"], 2, -5)).toEqual(["c", "a", "b"]);
    const l = layout();
    const edited = replaceBlock(l, "image-1", { id: "image-1", type: "image", url: "/b.jpg" });
    expect(edited.main[1].columns![0][0].url).toBe("/b.jpg");
    expect(l.main[1].columns![0][0].url).toBe("/a.jpg");
    expect(allBlocks(replaceBlock(l, "image-1", null)).map((b) => b.id)).toEqual(["text-1", "columns-1", "divider-1"]);
    const copy = cloneBlock(l, l.main[1]);
    expect(copy.id).toBe("columns-2");
    expect(copy.columns![0][0].id).toBe("image-2");
  });

  it("checks the layout before saving", () => {
    expect(checkLayout({ main: [], aside: [] })).toEqual({ key: "emptyMain" });
    expect(checkLayout(layout())).toBeNull();
    expect(checkLayout({ main: [{ id: "t", type: "text", markdown: " " }], aside: [] })).toEqual({ key: "textRequired", block: "t" });
    expect(checkLayout({ main: [{ id: "b", type: "button", label: "Vai", url: "javascript:x" }], aside: [] })?.key).toBe("buttonInvalid");
    expect(validUrl("//evil.example")).toBe(false);
    expect(validUrl("mailto:a@example.com")).toBe(true);
    expect(checkLayout(defaultLayout("space"))).toBeNull();
    expect(checkLayout(defaultLayout("platform"))).toBeNull();
  });

  it("uses the page filters only for filterable post blocks", () => {
    expect(postFilters({ id: "p", type: "posts", tag: "libri" }, { category: "viaggi" })).toEqual({ tag: "libri", category: undefined });
    expect(postFilters({ id: "p", type: "posts", tag: "libri", filterable: true }, { category: "viaggi" })).toEqual({
      tag: undefined,
      category: "viaggi",
    });
    expect(postFilters({ id: "p", type: "posts", tag: "libri", filterable: true }, {})).toEqual({ tag: "libri", category: undefined });
  });
});

describe("nested lists", () => {
  it("reads and replaces a region or a column", async () => {
    const { listAt, withList, resizeColumns } = await import("@/lib/layout");
    const l = layout();
    expect(listAt(l, "col:columns-1:0").map((b) => b.id)).toEqual(["image-1"]);
    const next = withList(l, "col:columns-1:1", [{ id: "d", type: "divider" }]);
    expect(next.main[1].columns![1]).toEqual([{ id: "d", type: "divider" }]);
    expect(withList(l, "aside", []).aside).toEqual([]);
    const three = resizeColumns(next.main[1], 3);
    expect(three.columns).toHaveLength(3);
    const two = resizeColumns({ ...three, columns: [[], [{ id: "a", type: "divider" }], [{ id: "b", type: "divider" }]] }, 2);
    expect(two.columns![1].map((b) => b.id)).toEqual(["a", "b"]);
  });
});

describe("pages", () => {
  it("lists the pages of each owner", () => {
    expect(pagesFor("space")).toEqual(["home", "category", "newsletter"]);
    expect(pagesFor("platform")).toEqual(["home", "blogs", "users", "tag", "category", "newsletter"]);
  });

  it("offers the content block only outside the home and email blocks only in the newsletter", () => {
    const types = (owner: "space" | "platform", place: "main" | "aside", page: LayoutPage) => typesFor(owner, place, page).map((b) => b.type);
    expect(types("space", "main", "home")).not.toContain("content");
    expect(types("space", "main", "home")).toContain("index");
    expect(types("platform", "main", "home")).not.toContain("index");
    expect(types("platform", "main", "users")).toContain("content");
    expect(types("platform", "aside", "users")).not.toContain("content");
    expect(types("space", "main", "newsletter")).toEqual(["content", "text", "posts", "image", "button", "divider"]);
    expect(types("space", "aside", "newsletter")).toEqual([]);
    const layout = defaultLayout("platform", "tag");
    expect(cannotAdd(layout, "content", "main", undefined, "tag")).toBe("single");
    expect(cannotAdd(layout, "identity", "main", undefined, "newsletter")).toBe("place");
  });

  it("starts every page from a layout the backend accepts", () => {
    for (const owner of ["space", "platform"] as const) {
      for (const page of pagesFor(owner)) {
        const layout = defaultLayout(owner, page);
        expect(checkLayout(layout, page), `${owner}/${page}`).toBeNull();
        expect(layout.main.some((b) => b.type === "content"), `${owner}/${page}`).toBe(page !== "home");
      }
    }
    expect(checkLayout({ main: [{ id: "d", type: "divider" }], aside: [] }, "blogs")).toEqual({ key: "contentRequired" });
  });
});
