import { describe, expect, it } from "vitest";

import { canonicalSnippetTag, replaceSnippetTags, snippetMap, stripSnippetTags } from "./snippets";

describe("snippet tags", () => {
  it("canonical form drops the Markdown escapes", () => {
    expect(canonicalSnippetTag("latest\\_posts:limit=2")).toBe("[[noct:latest_posts:limit=2]]");
  });

  it("replaces both forms outside inline code", () => {
    const out = replaceSnippetTags("a [[noct:x]] b \\[\\[noct:y\\_z\\]\\] `[[noct:k]]` c", (t) => `<${t}>`);
    expect(out).toBe("a <[[noct:x]]> b <[[noct:y_z]]> `[[noct:k]]` c");
  });

  it("keeps a tag when the callback returns null", () => {
    expect(replaceSnippetTags("[[noct:x]]", () => null)).toBe("[[noct:x]]");
  });

  it("strips tags but not fenced code", () => {
    expect(stripSnippetTags("uno [[noct:x]] due\n```\n[[noct:y]]\n```\n")).toBe("uno  due\n```\n[[noct:y]]\n```\n");
  });

  it("maps only the results that worked", () => {
    const map = snippetMap([
      { tag: "[[noct:a]]", name: "a", html: "<b>a</b>", text: "a", error: null },
      { tag: "[[noct:b]]", name: "b", html: "", text: "", error: "unknown" },
    ]);
    expect([...map!.keys()]).toEqual(["[[noct:a]]"]);
    expect(snippetMap([])).toBeUndefined();
  });
});
