import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("./shiki-highlighter", () => ({
  ensureLanguagesLoaded: async () => ({}),
  highlightCode: (_h: unknown, code: string) => `<pre><code>${code}</code></pre>`,
}));

import { renderMarkdown, renderPost } from "./markdown";

const lines = (n: number, extra: (i: number) => string = () => "") =>
  Array.from({ length: n }, (_, i) => `![a${i}](/m/${i}.jpg${extra(i)})`).join("\n");
const gal = (n: number, extra?: (i: number) => string) => "```gallery\n" + lines(n, extra) + "\n```";
const parse = async (md: string, opts = {}) => {
  const d = document.implementation.createHTMLDocument("");
  d.body.innerHTML = await renderMarkdown(md, opts);
  return d;
};

describe("mermaid fence", () => {
  it("keeps the source as an escaped code block for the client-side renderer", async () => {
    const html = await renderMarkdown("```mermaid\nflowchart LR\n  A[<b>x</b>] --> B\n```");
    expect(html).toContain('<div class="mermaid-diagram">');
    expect(html).toContain('class="language-mermaid"');
    expect(html).toContain("A[&lt;b&gt;x&lt;/b&gt;] --&gt; B");
    const host = document.createElement("div");
    host.innerHTML = html;
    expect(host.querySelector(".mermaid-diagram b")).toBeNull();
    expect(host.querySelector(".mermaid-diagram code")?.textContent).toBe("flowchart LR\n  A[<b>x</b>] --> B\n");
    expect(html).not.toContain("shiki");
  });
});

describe("copy buttons", () => {
  it("adds an icon copy button to inline code, not inside links or headings", async () => {
    const host = document.createElement("div");
    host.innerHTML = await renderMarkdown(
      "## Run `make`\n\nUse `kubectl get pods` or [`docs`](https://example.com).\n\n```bash\necho 1\n```",
      { copyCodeLabel: "Copy", copiedCodeLabel: "Copied" },
    );
    const inline = host.querySelectorAll(".code-inline");
    expect(inline).toHaveLength(1);
    const button = inline[0].querySelector("button.code-copy-button--inline")!;
    expect(inline[0].querySelector("code")?.textContent).toBe("kubectl get pods");
    expect(button.getAttribute("data-copy-text")).toBe("kubectl get pods");
    expect(button.getAttribute("aria-label")).toBe("Copy");
    expect(button.hasAttribute("data-icon-only")).toBe(true);
    expect(button.textContent).toBe("");
    // the code block keeps its own text button, the heading and the link stay untouched
    expect(host.querySelectorAll("pre .code-copy-button:not(.code-copy-button--inline)")).toHaveLength(1);
    expect(host.querySelector("h2 button, a button")).toBeNull();
  });
});

describe("carousel gallery", () => {
  it("renders one slide per image with the controls and the lightbox group", async () => {
    const md = "```gallery carousel\n![uno](https://example.com/1.jpg)\n![due](https://example.com/2.jpg \"sensitive\")\n![tre](https://example.com/3.jpg)\n```";
    const host = document.createElement("div");
    host.innerHTML = await renderMarkdown(md);
    const carousel = host.querySelector(".post-carousel")!;
    expect(carousel.getAttribute("data-count")).toBe("3");
    expect(carousel.querySelectorAll(".post-carousel__slide")).toHaveLength(3);
    expect(carousel.querySelectorAll("[data-carousel-step]")).toHaveLength(2);
    expect(carousel.querySelector(".post-carousel__count")?.textContent).toBe("1 / 3");
    // the sensitive slide keeps the blur wrapper, the others open the lightbox
    expect(carousel.querySelectorAll(".post-carousel__slide .sensitive-image-wrapper")).toHaveLength(1);
    expect(carousel.querySelectorAll("img[data-lightbox]")).toHaveLength(2);
    expect(host.querySelector(".post-gallery")).toBeNull();
  });
});

describe("gallery fence", () => {
  it.each([
    [1, "n1", 1, 0],
    [2, "n2", 2, 0],
    [3, "n3", 3, 0],
    [4, "n4", 4, 0],
    [5, "n4", 5, 1],
  ])("N=%i", async (n, mod, tiles, hidden) => {
    const d = await parse(gal(n));
    const g = d.querySelector(".post-gallery")!;
    expect(g.classList.contains(`post-gallery--${mod}`)).toBe(true);
    expect(g.getAttribute("role")).toBe("group");
    expect(g.getAttribute("aria-label")).toBe("Gallery");
    expect(g.querySelectorAll(".post-gallery__tile")).toHaveLength(tiles);
    expect(g.querySelectorAll(".post-gallery__tile--hidden")).toHaveLength(hidden);
    expect(g.querySelectorAll(".post-gallery__wrapper, .sensitive-image-wrapper")).toHaveLength(0);
    const img = g.querySelector("img")!;
    expect(img.getAttribute("data-lightbox")).toBe("1");
    expect(img.getAttribute("loading")).toBe("lazy");
    expect(img.getAttribute("data-gallery-index")).toBe("0");
    if (n === 5) {
      expect(g.querySelector(".post-gallery__more .post-gallery__count")!.textContent).toBe("+1");
      expect(g.querySelector(".post-gallery__count")!.getAttribute("aria-hidden")).toBe("true");
      expect(g.querySelectorAll(".post-gallery__tile")[3].classList.contains("post-gallery__more")).toBe(true);
    } else {
      expect(g.querySelector(".post-gallery__count")).toBeNull();
    }
  });

  it("12 lines render 10 tiles with +6", async () => {
    const d = await parse(gal(12));
    expect(d.querySelectorAll(".post-gallery__tile")).toHaveLength(10);
    expect(d.querySelector(".post-gallery__count")!.textContent).toBe("+6");
  });

  it("only the sensitive tile gets the wrapper", async () => {
    const d = await parse(gal(3, (i) => (i === 1 ? ' "sensitive:nudity"' : "")));
    const tiles = d.querySelectorAll(".post-gallery__tile");
    expect(tiles[1].querySelector(".sensitive-image-wrapper img")).not.toBeNull();
    expect(tiles[1].querySelector("img")!.hasAttribute("data-lightbox")).toBe(false);
    expect(tiles[1].querySelector(".lightbox-expand-btn")!.getAttribute("data-gallery-index")).toBe("1");
    expect(tiles[0].querySelector(".sensitive-image-wrapper")).toBeNull();
    expect(tiles[2].querySelector(".sensitive-image-wrapper")).toBeNull();
    expect(d.querySelectorAll(".sensitive-image-wrapper")).toHaveLength(1);
  });

  it("two galleries get different ids; custom label", async () => {
    const d = await parse(gal(2) + "\n\n" + gal(3), { galleryLabel: "Foto" });
    const gs = d.querySelectorAll(".post-gallery");
    expect(gs[0].getAttribute("data-gallery")).not.toBe(gs[1].getAttribute("data-gallery"));
    expect(gs[0].getAttribute("aria-label")).toBe("Foto");
  });

  it("sanitizes XSS in alt, url and title", async () => {
    const md =
      "```gallery\n" +
      '![x" onerror="alert(1)](/a.jpg "sensitive\\" onerror=\\"alert(2)")\n' +
      "![b](javascript:alert(3))\n" +
      "![c](/c.jpg)\n```";
    const html = await renderMarkdown(md);
    const d = await parse(md);
    expect(html).not.toMatch(/javascript:/i);
    d.querySelectorAll("*").forEach((el) => {
      expect(el.getAttributeNames().some((a) => a.startsWith("on"))).toBe(false);
    });
  });

  it("leaves plain images and other fences unchanged", async () => {
    const d = await parse("![p](/p.jpg)");
    expect(d.querySelector(".post-gallery")).toBeNull();
    expect(d.querySelector("img")!.getAttribute("data-lightbox")).toBe("1");
    expect(d.querySelector(".sensitive-image-wrapper")).toBeNull();
    const c = await parse("```js\nlet a = 1;\n```");
    expect(c.querySelector("pre")).not.toBeNull();
    expect(c.querySelector(".post-gallery")).toBeNull();
  });
});

describe("idPrefix", () => {
  const md = "## Intro\n\nText [1](#nota-1).\n\n" + gal(2);
  const notes = [{ idx: 1, content: "A note" }] as never;
  const ids = (html: string) => [...html.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]);

  it("keeps the ids unchanged without a prefix", async () => {
    const { html, headings } = await renderPost(md, { notes });
    expect(ids(html)).toEqual(["intro", "fnref-1", "fn-1"]);
    expect(html).toContain('href="#fn-1"');
    expect(html).toContain('href="#fnref-1"');
    expect(html).toContain('data-gallery="g1"');
    expect(headings[0].id).toBe("intro");
  });

  it("prefixes ids, in-document links and gallery groups", async () => {
    const { html, headings } = await renderPost(md, { notes, idPrefix: "p1-" });
    expect(ids(html)).toEqual(["p1-intro", "p1-fnref-1", "p1-fn-1"]);
    expect(html).toContain('href="#p1-fn-1"');
    expect(html).toContain('href="#p1-fnref-1"');
    expect(html).toContain('data-gallery="p1-g1"');
    expect(headings[0].id).toBe("p1-intro");
  });

  it("yields no duplicate ids across two prefixed posts", async () => {
    const a = await renderPost(md, { notes, idPrefix: "a-" });
    const b = await renderPost(md, { notes, idPrefix: "b-" });
    const all = [...ids(a.html), ...ids(b.html)];
    expect(new Set(all).size).toBe(all.length);
  });
});

describe("snippets", () => {
  const ok = (tag: string, html: string) => ({ tag, name: "x", html, text: "", error: null });

  it("puts the HTML of a tag alone in its paragraph in place of the paragraph", async () => {
    const d = await parse("Intro\n\n\\[\\[noct:latest\\_posts\\]\\]\n\nFine", {
      snippets: [ok("[[noct:latest_posts]]", '<ul class="noct-latest-posts"><li><a href="https://example.com/p">P</a></li></ul>')],
    });
    const block = d.querySelector(".noct-snippet-block")!;
    expect(block.parentElement!.tagName).toBe("BODY");
    expect(block.querySelector("ul.noct-latest-posts a")!.getAttribute("href")).toBe("https://example.com/p");
  });

  it("keeps inline tags inline, sanitizes again and leaves failed or code tags as text", async () => {
    const d = await parse("Ciao [[noct:firma]] e [[noct:nessuno]] e `[[noct:firma]]`", {
      snippets: [ok("[[noct:firma]]", '<em onclick="x()">Anna</em><script>alert(1)</script>')],
    });
    const span = d.querySelector("p > .noct-snippet-inline")!;
    expect(span.innerHTML).toBe("<em>Anna</em>");
    expect(d.body.textContent).toContain("[[noct:nessuno]]");
    expect(d.querySelector("code")!.textContent).toBe("[[noct:firma]]");
  });

  it("without results the tags stay as text and are never wiki links", async () => {
    const d = await parse("[[noct:latest_posts]] [[pagina]]", { wikiLinks: { hrefFor: (s: string) => `/w/${s}` } });
    expect(d.querySelectorAll("a.wikilink")).toHaveLength(1);
    expect(d.body.textContent).toContain("[[noct:latest_posts]]");
  });
});
