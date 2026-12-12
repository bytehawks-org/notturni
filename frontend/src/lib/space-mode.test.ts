import { describe, expect, it } from "vitest";

import { articlesOf, hasIntegratedWiki, isWikiPage } from "./space-mode";

const article = { content_kind: "article" as const };
const page = { content_kind: "wiki" as const };

describe("integrated wiki of a blog", () => {
  it("exists only for blogs that turned it on", () => {
    expect(hasIntegratedWiki({ kind: "blog", wiki_enabled: true })).toBe(true);
    expect(hasIntegratedWiki({ kind: "blog", wiki_enabled: false })).toBe(false);
    // wiki and docs Spaces are made of pages: their home is already the index
    expect(hasIntegratedWiki({ kind: "wiki", wiki_enabled: true })).toBe(false);
    expect(hasIntegratedWiki(null)).toBe(false);
  });

  it("recognizes wiki pages in every Space type", () => {
    expect(isWikiPage({ kind: "blog" }, page)).toBe(true);
    expect(isWikiPage({ kind: "blog" }, article)).toBe(false);
    expect(isWikiPage({ kind: "docs" }, article)).toBe(true);
  });

  it("keeps the pages out of the article lists of a blog only", () => {
    expect(articlesOf({ kind: "blog" }, [article, page])).toEqual([article]);
    expect(articlesOf({ kind: "wiki" }, [page])).toEqual([page]);
  });
});
