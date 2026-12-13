import "server-only";

import DOMPurify from "isomorphic-dompurify";
import { JSDOM } from "jsdom";
import MarkdownIt from "markdown-it";

import { galleryLayout, galleryModeFromInfo, parseGalleryBody } from "./gallery";
import { codeBlockMarkdownPlugin, textAlignMarkdownPlugin, underlineMarkdownPlugin } from "./markdown-format-extensions";
import { REVALIDATE_SECONDS } from "./revalidate";
import { ensureLanguagesLoaded, highlightCode } from "./shiki-highlighter";
import { responsiveImage } from "./responsive-image";
import { PLACEHOLDER_RE, placeholder, replaceSnippetTags, snippetMap, stripSnippetTags } from "./snippets";
import type { PostNote, SnippetResult } from "./types";

// Same resolution as server-api.ts::BACKEND_INTERNAL_URL — an endpoint
// internal to the compose network, different from the public URL that resolves only in
// the browser (see CLAUDE.md).
const BACKEND_INTERNAL_URL =
  process.env.NOCT_BACKEND_INTERNAL_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8000";

// The link preview fetch goes to an arbitrary external site: an
// explicit timeout stops a slow host from blocking the rendering
// of the post page. On timeout, the card degrades (hostname/URL only).
const LINK_PREVIEW_TIMEOUT_MS = 2000;

// The backend stores raw, untrusted Markdown (it can also come from
// direct API calls, not only from the WYSIWYG editor) — see API.md:
// "conversion to HTML (with sanitization) is the frontend's responsibility at
// read time". `html: false` already stops markdown-it from passing through
// HTML tags written by hand in the source; DOMPurify is still
// a second barrier on the HTML that markdown-it itself generates (e.g. src of
// images/links), defense in depth more than redundancy.
const renderer = new MarkdownIt({ html: false, linkify: true, breaks: false })
  .use(underlineMarkdownPlugin)
  .use(textAlignMarkdownPlugin)
  .use(codeBlockMarkdownPlugin);

interface GalleryEnv {
  galleryCount?: number;
  galleryLabel?: string;
  galleryIdPrefix?: string;
}

interface SnippetEnv {
  /** Results that worked, by canonical tag (see lib/snippets.ts). */
  snippets?: Map<string, SnippetResult>;
  /** Expanded tags in order of appearance: the placeholder `n` is `snippetsUsed[n]`. */
  snippetsUsed?: SnippetResult[];
}

// `[[noct:...]]` tags (`snippets` module): before the inline parsing, each tag with a result
// becomes a placeholder of private-use characters, so that emphasis, linkify and the escapes do
// not touch it; `insertSnippets` then puts the HTML of the snippet in its place. Fenced and
// indented code never reach this rule (they are not `inline` tokens); inline code is skipped.
renderer.core.ruler.before("inline", "noct_snippets", (state) => {
  const env = state.env as SnippetEnv;
  if (!env.snippets) return;
  const used = (env.snippetsUsed ??= []);
  for (const token of state.tokens) {
    if (token.type !== "inline") continue;
    token.content = replaceSnippetTags(token.content, (tag) => {
      const result = env.snippets!.get(tag);
      if (!result) return null;
      used.push(result);
      return placeholder(used.length - 1);
    });
  }
});

/** Replaces the placeholders with the HTML of the snippets, sanitized again. A tag alone in its
 * paragraph takes the place of the paragraph (block snippets: lists, tables). Runs last, so that
 * mentions, hashtags and wiki links never rewrite what a snippet produced. */
function insertSnippets(document: Document, used: SnippetResult[]): void {
  const view = document.defaultView;
  if (!view || used.length === 0) return;
  const walker = document.createTreeWalker(document.body, view.NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    if ((n as Text).data.includes("\uE000")) nodes.push(n as Text);
  }
  const build = (n: number, block: boolean) => {
    const el = document.createElement(block ? "div" : "span");
    el.className = block ? "noct-snippet-block" : "noct-snippet-inline";
    el.setAttribute("data-snippet", used[n]?.name ?? "");
    el.innerHTML = DOMPurify.sanitize(used[n]?.html ?? "");
    return el;
  };
  for (const node of nodes) {
    const parent = node.parentElement;
    const alone = node.data.trim().match(/^\uE000(\d+)\uE001$/);
    if (alone && parent?.tagName === "P" && parent.childNodes.length === 1) {
      parent.replaceWith(build(Number(alone[1]), true));
      continue;
    }
    const frag = document.createDocumentFragment();
    let last = 0;
    for (const m of node.data.matchAll(PLACEHOLDER_RE)) {
      if ((m.index ?? 0) > last) frag.append(document.createTextNode(node.data.slice(last, m.index)));
      frag.append(build(Number(m[1]), false));
      last = (m.index ?? 0) + m[0].length;
    }
    if (last < node.data.length) frag.append(document.createTextNode(node.data.slice(last)));
    node.replaceWith(frag);
  }
}

// ```gallery block: one image line per tile (see lib/gallery.ts). It emits
// plain <img> (title "sensitive" included): the blur wrapper is then
// applied only to the truly sensitive tiles by `wrapSensitiveImages`, in the
// pipeline. All text and URLs are escaped here, and the HTML still goes through
// DOMPurify. The other fences stay unchanged.
const defaultFenceRule = renderer.renderer.rules.fence!;
renderer.renderer.rules.fence = (tokens, idx, options, env, slf) => {
  const token = tokens[idx];
  const lang = renderer.utils.unescapeAll(token.info).trim().split(/\s+/)[0];
  // ```mermaid: the source stays a code block (readable without JavaScript); MermaidProvider draws it client-side
  if (lang === "mermaid") {
    const source = renderer.utils.escapeHtml(token.content);
    return `<div class="mermaid-diagram"><pre class="mermaid-source"><code class="language-mermaid">${source}</code></pre></div>\n`;
  }
  const mode = galleryModeFromInfo(renderer.utils.unescapeAll(token.info));
  if (mode === null) return defaultFenceRule(tokens, idx, options, env, slf);

  const e = env as GalleryEnv;
  const esc = renderer.utils.escapeHtml;
  const items = parseGalleryBody(token.content).filter((it) => renderer.validateLink(it.url));
  if (items.length === 0) return "";
  e.galleryCount = (e.galleryCount ?? 0) + 1;
  const id = `${e.galleryIdPrefix ?? ""}g${e.galleryCount}`;
  const layout = galleryLayout(items.length);
  const tiles = items.map((it, i) => {
    const src = esc(renderer.normalizeLink(it.url));
    const title = it.sensitive && it.title ? ` title="${esc(it.title)}"` : "";
    const img = `<img src="${src}" alt="${esc(it.alt)}"${title} data-gallery="${id}" data-gallery-index="${i}">`;
    const more = i === 3 && layout.overflow > 0;
    const cls = ["post-gallery__tile"];
    if (i >= 4) cls.push("post-gallery__tile--hidden");
    if (more) cls.push("post-gallery__more");
    const count = more ? `<span class="post-gallery__count" aria-hidden="true">+${layout.overflow}</span>` : "";
    return `<div class="${cls.join(" ")}">${img}${count}</div>`;
  });
  const label = esc(e.galleryLabel ?? "Gallery");
  if (mode === "carousel") {
    // one image at a time with CSS scroll-snap (swipe, scroll and arrow keys work without JavaScript);
    // CarouselProvider adds the previous/next buttons and the counter. The whole image is shown (object-fit: contain).
    const slides = items.map((it, i) => {
      const src = esc(renderer.normalizeLink(it.url));
      const title = it.sensitive && it.title ? ` title="${esc(it.title)}"` : "";
      const img = `<img src="${src}" alt="${esc(it.alt)}"${title} data-gallery="${id}" data-gallery-index="${i}">`;
      return `<div class="post-carousel__slide" data-index="${i}">${img}</div>`;
    });
    return (
      `<div class="post-carousel" data-gallery="${id}" data-count="${items.length}" role="group" aria-label="${label}">` +
      `<div class="post-carousel__track" tabindex="0">${slides.join("")}</div>` +
      `<button type="button" class="post-carousel__nav post-carousel__nav--prev" data-carousel-step="-1">&#8249;</button>` +
      `<button type="button" class="post-carousel__nav post-carousel__nav--next" data-carousel-step="1">&#8250;</button>` +
      `<span class="post-carousel__count" aria-hidden="true">1 / ${items.length}</span></div>\n`
    );
  }
  return `<div class="post-gallery post-gallery--${layout.modifier}" data-gallery="${id}" role="group" aria-label="${label}">${tiles.join("")}</div>\n`;
};

/** An image flagged as sensitive by automatic moderation (see
 * API.md) is inserted by the editor as `![alt](url "sensitive")`: the
 * title "sensitive" is the convention that carries the
 * information inside the Markdown, without a dedicated table. Here we transform it
 * into a blurred block, clickable to reveal it — a pure CSS trick
 * (hidden checkbox + ~ selector), no client-side JavaScript.
 *
 * It also adds the enlarge button (refinement #1,
 * components/Lightbox.tsx): it appears only after the reveal (same CSS trick,
 * `.sensitive-image-toggle:checked ~ .lightbox-expand-btn`), never on the
 * same click that reveals the image — the Lightbox itself (client-side)
 * catches the click on this button through global delegation, no other
 * JS is needed here. Non-sensitive images are instead clickable at once,
 * marked `data-lightbox` in `renderPipeline`.
 *
 * Mutates `document` in place: it is part of the `renderMarkdown` pipeline, which
 * makes a single DOM parse for all transformations. */
function wrapSensitiveImages(document: Document, expandImageLabel: string): void {
  document.querySelectorAll('img[title^="sensitive"]').forEach((img) => {
    const wrapper = document.createElement("label");
    wrapper.className = "sensitive-image-wrapper";
    const toggle = document.createElement("input");
    toggle.type = "checkbox";
    toggle.className = "sensitive-image-toggle";
    const overlay = document.createElement("span");
    overlay.className = "sensitive-image-overlay";
    overlay.textContent = "Contenuto sensibile — clicca per vedere";
    const src = img.getAttribute("src") ?? "";
    const expandBtn = document.createElement("button");
    expandBtn.type = "button";
    expandBtn.className = "lightbox-expand-btn";
    expandBtn.setAttribute("data-lightbox-src", src);
    expandBtn.setAttribute("data-lightbox-alt", img.getAttribute("alt") ?? "");
    expandBtn.setAttribute("aria-label", expandImageLabel);
    expandBtn.innerHTML =
      '<svg viewBox="0 0 18 18" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M11 3.5h3.5V7"/><path d="M14.5 3.5 10 8"/><path d="M7 14.5H3.5V11"/><path d="M3.5 14.5 8 10"/></svg>';
    img.replaceWith(wrapper);
    wrapper.append(toggle, img, overlay, expandBtn);
  });
}

interface LinkPreviewData {
  title: string | null;
  description: string | null;
  image: string | null;
}

const stripUrl = (u: string): string => u.trim().replace(/\/+$/, "");

/** Removes `el` if it is a paragraph whose only content is the `href` URL (link or plain text). */
function removePlainLinkParagraph(el: Element | null, href: string): void {
  if (el?.tagName !== "P") return;
  if (stripUrl(el.textContent ?? "") === stripUrl(href)) el.remove();
}

/** A link saved as a card by the editor (CLAUDE.md #1) is inserted as
 * `[url](url "card")`: the title "card" follows the same convention as
 * "sensitive" on images. Here we fetch the preview (always live,
 * never a stored copy: see frontend/src/components/editor/LinkPreviewCard.tsx)
 * and we replace the plain link with the card. If the fetch fails (site
 * unreachable, timeout) the card degrades to hostname/URL only, never a
 * page rendering error.
 *
 * Mutates `document` in place (see `wrapSensitiveImages`). */
async function resolveLinkCards(document: Document): Promise<void> {
  const cardLinks = Array.from(document.querySelectorAll('a[title="card"]'));
  if (cardLinks.length === 0) return;

  await Promise.all(
    cardLinks.map(async (a) => {
      const href = a.getAttribute("href");
      if (!href) return;

      let preview: LinkPreviewData | null = null;
      try {
        // The backend has its own cache (Redis + a dedicated table,
        // shared/deduplicated per URL — app/domain/link_preview.py): no longer
        // needs `no-store` here; the same time window as the other
        // public fetches is enough, and the post page with a link card
        // can become cacheable again instead of staying always dynamic.
        const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/link-preview?url=${encodeURIComponent(href)}`, {
          next: { revalidate: REVALIDATE_SECONDS },
          signal: AbortSignal.timeout(LINK_PREVIEW_TIMEOUT_MS),
        });
        if (res.ok) preview = (await res.json()) as LinkPreviewData;
      } catch {
        // network unavailable or timeout: the card degrades to a plain link below.
      }

      let hostname = href;
      try {
        hostname = new URL(href).hostname;
      } catch {
        // relative/invalid href: we show the text as it is.
      }

      const card = document.createElement("a");
      card.className = "link-preview-card";
      card.setAttribute("href", href);
      card.setAttribute("target", "_blank");
      card.setAttribute("rel", "noopener noreferrer nofollow");

      if (preview?.image) {
        const img = document.createElement("img");
        img.setAttribute("src", preview.image);
        img.setAttribute("alt", "");
        img.setAttribute("loading", "lazy");
        img.setAttribute("decoding", "async");
        card.append(img);
      }
      const body = document.createElement("span");
      body.className = "link-preview-card-body";
      const host = document.createElement("span");
      host.className = "link-preview-card-host";
      host.textContent = hostname;
      const title = document.createElement("span");
      title.className = "link-preview-card-title";
      title.textContent = preview?.title || href;
      body.append(host, title);
      if (preview?.description) {
        const description = document.createElement("span");
        description.className = "link-preview-card-description";
        description.textContent = preview.description;
        body.append(description);
      }
      card.append(body);
      // With a successful preview, the text link pasted just before is redundant: the paragraph
      // that contains only that URL is removed (it stays in the editor, it is the author's text).
      if (preview?.title) removePlainLinkParagraph(a.parentElement?.previousElementSibling ?? null, href);
      a.replaceWith(card);
    })
  );
}

// Same syntax as app/domain/mentions.py (backend): an `@` not preceded by a
// word character or `@`, followed by a valid username (lowercase/digits with
// internal `-`/`_`). Group 1 is the optional character that precedes the `@`.
const MENTION_RE = /(^|[^\w@])@([a-z0-9]+(?:[-_][a-z0-9]+)*)/g;

/** Turns the @mentions in the text into links
 * to the public profile of the mentioned user. It works only on text nodes,
 * skipping those already inside a link, `code` or `pre`.
 *
 * Mutates `document` in place (see `wrapSensitiveImages`). */
function linkifyMentions(document: Document): void {
  const view = document.defaultView;
  if (!view) return;
  const NodeFilter = view.NodeFilter;
  const skip = new Set(["A", "CODE", "PRE"]);

  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const textNodes: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const parent = (n as Text).parentElement;
    let el: Element | null = parent;
    let skipped = false;
    while (el) {
      if (skip.has(el.tagName)) {
        skipped = true;
        break;
      }
      el = el.parentElement;
    }
    MENTION_RE.lastIndex = 0;
    if (!skipped && MENTION_RE.test((n as Text).data)) textNodes.push(n as Text);
  }

  for (const node of textNodes) {
    const frag = document.createDocumentFragment();
    const text = node.data;
    let lastIndex = 0;
    MENTION_RE.lastIndex = 0;
    let match: RegExpExecArray | null;
    while ((match = MENTION_RE.exec(text)) !== null) {
      const [, lead, username] = match;
      const start = match.index + lead.length;
      if (start > lastIndex) frag.append(document.createTextNode(text.slice(lastIndex, start)));
      const a = document.createElement("a");
      a.setAttribute("href", `/u/${username}`);
      a.className = "mention";
      a.textContent = `@${username}`;
      frag.append(a);
      lastIndex = MENTION_RE.lastIndex;
    }
    if (lastIndex < text.length) frag.append(document.createTextNode(text.slice(lastIndex)));
    node.replaceWith(frag);
  }
}

// Internal links of the wiki/docs spaces: `[[page]]` or `[[page|text]]`. Same rule as the
// `wiki` module of the backend (modules/wiki/src/rules.rs): the target is normalized like a slug.
const WIKILINK_RE = /\[\[([^[\]\n|]{1,200}?)(?:\|([^[\]\n]{0,200}?))?\]\]/g;

/** Slug of a `[[...]]` target: lowercase, without accents, only `[a-z0-9]` separated by `-`. */
export function wikiSlug(raw: string): string {
  return raw
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 255);
}

/** Turns the `[[link]]` into links to the pages of the space. Like
 * `linkifyMentions`, it works only on text nodes outside links and code. Mutates `document` in place. */
function linkifyWikiLinks(document: Document, hrefFor: (slug: string) => string): void {
  const view = document.defaultView;
  if (!view) return;
  const skip = new Set(["A", "CODE", "PRE"]);
  const walker = document.createTreeWalker(document.body, view.NodeFilter.SHOW_TEXT);
  const textNodes: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    let el: Element | null = (n as Text).parentElement;
    let skipped = false;
    while (el) {
      if (skip.has(el.tagName)) {
        skipped = true;
        break;
      }
      el = el.parentElement;
    }
    WIKILINK_RE.lastIndex = 0;
    if (!skipped && WIKILINK_RE.test((n as Text).data)) textNodes.push(n as Text);
  }

  for (const node of textNodes) {
    const frag = document.createDocumentFragment();
    const text = node.data;
    let lastIndex = 0;
    WIKILINK_RE.lastIndex = 0;
    let match: RegExpExecArray | null;
    while ((match = WIKILINK_RE.exec(text)) !== null) {
      // `[[noct:...]]` is a snippet tag (lib/snippets.ts), not a link
      if (match[1].trim().startsWith("noct:")) continue;
      const slug = wikiSlug(match[1]);
      if (!slug) continue;
      if (match.index > lastIndex) frag.append(document.createTextNode(text.slice(lastIndex, match.index)));
      const a = document.createElement("a");
      a.setAttribute("href", hrefFor(slug));
      a.className = "wikilink";
      a.textContent = (match[2] ?? "").trim() || match[1].trim();
      frag.append(a);
      lastIndex = WIKILINK_RE.lastIndex;
    }
    if (lastIndex < text.length) frag.append(document.createTextNode(text.slice(lastIndex)));
    node.replaceWith(frag);
  }
}

// Like `extract_hashtags` of the backend (crates/noct-posts/src/rules.rs): a `#` not preceded by a
// word character, then a tag of at most 30 characters. Group 1 is the preceding character.
const HASHTAG_RE = /(^|[^\p{L}\p{N}_&])#([A-Za-z0-9][A-Za-z0-9_-]{0,29})/gu;
const VALID_TAG_RE = /^[a-z0-9]+(-[a-z0-9]+)*$/;

/** Turns into links to the `/tag/{tag}` page the #hashtags in the text that are really tags of the post
 * (`tags`: the backend keeps at most 5, the others are not tags). Skips links, `code` and `pre`.
 *
 * Mutates `document` in place (see `wrapSensitiveImages`). */
function linkifyHashtags(document: Document, tags: string[]): void {
  const view = document.defaultView;
  if (!view || tags.length === 0) return;
  const known = new Set(tags);
  const skip = new Set(["A", "CODE", "PRE"]);
  const walker = document.createTreeWalker(document.body, view.NodeFilter.SHOW_TEXT);
  const textNodes: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    let el: Element | null = (n as Text).parentElement;
    let skipped = false;
    while (el) {
      if (skip.has(el.tagName)) { skipped = true; break; }
      el = el.parentElement;
    }
    if (!skipped && (n as Text).data.includes("#")) textNodes.push(n as Text);
  }
  for (const node of textNodes) {
    const text = node.data;
    const frag = document.createDocumentFragment();
    let last = 0;
    let changed = false;
    for (const m of text.matchAll(HASHTAG_RE)) {
      const tag = m[2].toLowerCase().replace(/_/g, "-");
      if (!VALID_TAG_RE.test(tag) || !known.has(tag)) continue;
      const start = (m.index ?? 0) + m[1].length;
      if (start > last) frag.append(document.createTextNode(text.slice(last, start)));
      const a = document.createElement("a");
      a.setAttribute("href", `/tag/${encodeURIComponent(tag)}`);
      a.className = "hashtag";
      a.textContent = `#${m[2]}`;
      frag.append(a);
      last = start + 1 + m[2].length;
      changed = true;
    }
    if (!changed) continue;
    if (last < text.length) frag.append(document.createTextNode(text.slice(last)));
    node.replaceWith(frag);
  }
}

/** Renders the *inline* Markdown of a single note (no block wrapper),
 * sanitized. Used for the footnote list and the bibliography. */
export function renderNoteInline(markdown: string): string {
  return DOMPurify.sanitize(renderer.renderInline(markdown.trim()));
}

/** Renders a free Markdown block (images, links, paragraphs) without the
 * full `renderMarkdown` pipeline: no extra JSDOM parse, no
 * link preview cards (network fetches to external sites) nor wrapping of
 * sensitive images — it makes no sense for a footer shown on every
 * platform and every blog page. Only render and sanitization. */
export function renderSimpleMarkdown(markdown: string): string {
  return DOMPurify.sanitize(renderer.render(markdown.trim()));
}

function plainText(html: string): string {
  return DOMPurify.sanitize(html, { ALLOWED_TAGS: [] }).replace(/\s+/g, " ").trim();
}

// Note marker in the body: the link `[n](#nota-n)` produced by the editor
// (it survives the serializer round-trip), or the text form
// `[^n]` used by whoever writes via the API.
const BARE_NOTE_REF_RE = /\[\^(\d{1,3})\]/g;

/** Citation line with the optional bibliographic fields of a note (modal
 * "Note" in the editor), below the free text — `null` if the note has
 * none. Built with DOM nodes (never concatenation of raw HTML). Unlike
 * `note.content`, these fields do not go through
 * `renderNoteInline`/DOMPurify: they are plain text inserted as
 * `textContent`. */
function buildNoteCitationElement(
  document: Document,
  note: {
    author?: string | null;
    title?: string | null;
    source?: string | null;
    issued?: string | null;
    page?: string | null;
    isbn?: string | null;
    doi?: string | null;
    url?: string | null;
  }
): HTMLElement | null {
  if (!note.author && !note.title && !note.source && !note.issued && !note.page && !note.isbn && !note.doi && !note.url) return null;

  const p = document.createElement("p");
  p.className = "footnote-citation";
  const parts: (string | HTMLElement)[] = [];
  if (note.author) parts.push(note.author);
  if (note.title) {
    const em = document.createElement("em");
    em.textContent = note.title;
    parts.push(em);
  }
  if (note.source) parts.push(note.source);
  if (note.issued) parts.push(note.issued);
  if (note.page) parts.push(`p. ${note.page}`);
  if (note.isbn) parts.push(`ISBN ${note.isbn}`);

  parts.forEach((part, i) => {
    if (i > 0) p.append(" · ");
    p.append(part);
  });

  if (note.doi) {
    if (parts.length > 0 || p.childNodes.length > 0) p.append(" · ");
    const a = document.createElement("a");
    a.setAttribute("href", `https://doi.org/${note.doi}`);
    a.setAttribute("target", "_blank");
    a.setAttribute("rel", "noopener noreferrer nofollow");
    a.textContent = `doi.org/${note.doi}`;
    p.append(a);
  }

  // A generic link (unlike the DOI, it does not by itself imply a fixed domain)
  // only if it differs from the doi.org page already shown above. The scheme
  // is already validated on write (app/domain/notes.py::_clean_url), but here
  // it ends directly in an href after the last DOMPurify of the pipeline
  // (see the comment above the function): a second check also protects
  // rows saved before that validation.
  if (note.url && /^https?:\/\//i.test(note.url) && !(note.doi && note.url.includes(`doi.org/${note.doi}`))) {
    if (parts.length > 0 || p.childNodes.length > 0) p.append(" · ");
    const a = document.createElement("a");
    a.setAttribute("href", note.url);
    a.setAttribute("target", "_blank");
    a.setAttribute("rel", "noopener noreferrer nofollow");
    a.textContent = note.url.replace(/^https?:\/\//, "");
    p.append(a);
  }

  return p;
}

/** Turns the note markers in the text into superscript references
 * (with the note text as tooltip) and appends the numbered list at the
 * footer. The source is the structured `notes` list, not the body.
 *
 * Mutates `document` in place (see `wrapSensitiveImages`). */
function renderFootnotes(document: Document, notes: PostNote[], labels: FootnoteLabels, idPrefix = ""): void {
  if (notes.length === 0) return;
  const view = document.defaultView;
  if (!view) return;
  const NodeFilter = view.NodeFilter;

  const byIdx = new Map(notes.map((n) => [n.idx, n]));
  const titleOf = (idx: number) => plainText(renderNoteInline(byIdx.get(idx)?.content ?? ""));

  const makeRef = (idx: number): HTMLElement => {
    const sup = document.createElement("sup");
    const known = byIdx.has(idx);
    sup.className = known ? "footnote-ref" : "footnote-ref footnote-ref--missing";
    if (known) {
      sup.id = `${idPrefix}fnref-${idx}`;
      sup.setAttribute("title", titleOf(idx));
      const a = document.createElement("a");
      a.setAttribute("href", `#${idPrefix}fn-${idx}`);
      a.textContent = String(idx);
      sup.append(a);
    } else {
      sup.textContent = String(idx);
    }
    return sup;
  };

  // 1) link markers [n](#nota-n)
  document.querySelectorAll("a[href]").forEach((a) => {
    const href = a.getAttribute("href") ?? "";
    const m = /^#nota-(\d{1,3})$/.exec(href);
    if (m) a.replaceWith(makeRef(Number(m[1])));
  });

  // 2) text markers [^n] (outside code/pre/link)
  const skip = new Set(["A", "CODE", "PRE"]);
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const textNodes: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    let el: Element | null = (n as Text).parentElement;
    let skipped = false;
    while (el) {
      if (skip.has(el.tagName)) { skipped = true; break; }
      el = el.parentElement;
    }
    BARE_NOTE_REF_RE.lastIndex = 0;
    if (!skipped && BARE_NOTE_REF_RE.test((n as Text).data)) textNodes.push(n as Text);
  }
  for (const node of textNodes) {
    const frag = document.createDocumentFragment();
    const text = node.data;
    let last = 0;
    BARE_NOTE_REF_RE.lastIndex = 0;
    let match: RegExpExecArray | null;
    while ((match = BARE_NOTE_REF_RE.exec(text)) !== null) {
      if (match.index > last) frag.append(document.createTextNode(text.slice(last, match.index)));
      frag.append(makeRef(Number(match[1])));
      last = BARE_NOTE_REF_RE.lastIndex;
    }
    if (last < text.length) frag.append(document.createTextNode(text.slice(last)));
    node.replaceWith(frag);
  }

  // 3) footer list
  const section = document.createElement("section");
  section.className = "footnotes";
  const heading = document.createElement("h2");
  heading.className = "footnotes-title";
  heading.textContent = labels.title;
  const ol = document.createElement("ol");
  for (const note of [...notes].sort((a, b) => a.idx - b.idx)) {
    const li = document.createElement("li");
    li.id = `${idPrefix}fn-${note.idx}`;
    li.innerHTML = `${renderNoteInline(note.content)} <a class="footnote-backref" href="#${idPrefix}fnref-${note.idx}" aria-label="${labels.backToText}">↩</a>`;
    const citation = buildNoteCitationElement(document, note);
    if (citation) li.append(citation);
    ol.append(li);
  }
  section.append(heading, ol);
  document.body.append(section);
}

export interface FootnoteLabels {
  title: string;
  backToText: string;
}

const DEFAULT_FOOTNOTE_LABELS: FootnoteLabels = { title: "Note", backToText: "Torna al testo" };

export interface PostHeading {
  id: string;
  text: string;
  level: 1 | 2 | 3;
}

const slugifyHeading = (text: string): string =>
  text
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 60) || "sezione";

/** Mockup 1a ("In this post"): assigns a stable id to the h1/h2/h3 of the post *body*
 * (separate from the post title, an element in the page header,
 * not in the Markdown rendered here) and returns the list
 * for the side index. Mutates `document` in place. */
function anchorHeadings(document: Document, idPrefix = ""): PostHeading[] {
  const seen = new Map<string, number>();
  const headings: PostHeading[] = [];
  const levelByTag: Record<string, 1 | 2 | 3> = { H1: 1, H2: 2, H3: 3 };
  document.querySelectorAll("h1, h2, h3").forEach((el) => {
    if (el.closest(".footnotes")) return;
    const text = (el.textContent ?? "").replace(/\s+/g, " ").trim();
    if (!text) return;
    const base = slugifyHeading(text);
    const n = (seen.get(base) ?? 0) + 1;
    seen.set(base, n);
    const id = `${idPrefix}${n === 1 ? base : `${base}-${n}`}`;
    el.id = id;
    headings.push({ id, text, level: levelByTag[el.tagName] });
  });
  return headings;
}

export interface RenderOptions {
  /** If true, the @mentions become links to the profile (the
   * blog owner can disable them). Default: true. */
  mentions?: boolean;
  /** Wiki/docs spaces: if present, the `[[page]]` become links; `hrefFor` builds the href from the slug. */
  wikiLinks?: { hrefFor: (slug: string) => string };
  /** Effective tags of the post: the #hashtags in the text that appear there become links to `/tag/{tag}`. */
  tags?: string[];
  /** Footnotes of the post. If present, the markers
   * in the text become superscript references and the list is appended. */
  notes?: PostNote[];
  /** Labels of the notes list in the interface language (next-intl). */
  footnoteLabels?: FootnoteLabels;
  /** Label of the enlarge button on images flagged as
   * sensitive (Common.expandImage, next-intl) — this pipeline runs
   * server-side without its own request/language context, so the caller must pass it.
   * Default in Italian for callers that do not pass it yet
   * (static pages, `excerpt`). */
  expandImageLabel?: string;
  /** Labels of the "copy" button on code blocks (syntax highlighting block),
   * same reason/default as `expandImageLabel`. */
  copyCodeLabel?: string;
  copiedCodeLabel?: string;
  /** aria-label of the `gallery` groups (default "Gallery"). */
  galleryLabel?: string;
  /** Prefix for every generated id (headings, footnotes, gallery groups) and the matching in-document
   * `#...` links. Needed when several posts share one page (stream view). Default: no prefix. */
  idPrefix?: string;
  /** Expanded `[[noct:...]]` tags of the content (`snippets` field of the post or page). The tags
   * without a working result stay as text. */
  snippets?: SnippetResult[];
}

export interface RenderedPost {
  html: string;
  headings: PostHeading[];
}

/** "Copy" button on every code block (syntax highlighting block),
 * regardless of whether the language/highlighting succeeded. The text to copy is taken from
 * `textContent` (already decoded from the HTML entities by JSDOM),
 * never from the raw Markdown source — so it copies exactly what Shiki rendered,
 * spaces included.
 * The click-to-clipboard is handled client-side by CodeCopyProvider (global delegation,
 * same principle as LightboxProvider): only the markup here. */
function injectCopyButtons(document: Document, copyLabel: string, copiedLabel: string): void {
  document.querySelectorAll("pre").forEach((pre) => {
    const code = pre.querySelector("code");
    if (!code) return;
    const button = document.createElement("button");
    button.type = "button";
    button.className = "code-copy-button";
    button.setAttribute("data-copy-text", code.textContent ?? "");
    button.setAttribute("data-label-copy", copyLabel);
    button.setAttribute("data-label-copied", copiedLabel);
    button.setAttribute("aria-label", copyLabel);
    button.textContent = copyLabel;
    pre.appendChild(button);
  });
  // inline code: a small icon button; not inside links (a button in an <a> is invalid) nor headings (index text)
  document.querySelectorAll("code").forEach((code) => {
    if (code.closest("pre, a, h1, h2, h3, h4, h5, h6, .code-inline")) return;
    const text = code.textContent ?? "";
    if (text.trim() === "") return;
    const wrapper = document.createElement("span");
    wrapper.className = "code-inline";
    code.replaceWith(wrapper);
    wrapper.appendChild(code);
    const button = document.createElement("button");
    button.type = "button";
    button.className = "code-copy-button code-copy-button--inline";
    button.setAttribute("data-copy-text", text);
    button.setAttribute("data-label-copy", copyLabel);
    button.setAttribute("data-label-copied", copiedLabel);
    button.setAttribute("data-icon-only", "");
    button.setAttribute("aria-label", copyLabel);
    button.setAttribute("title", copyLabel);
    button.innerHTML = INLINE_COPY_ICONS;
    wrapper.appendChild(button);
  });
}

/** Icons of the inline copy button: "copy" and "done", switched by `data-copied` in globals.css. */
const INLINE_COPY_ICONS =
  '<svg class="code-copy-icon--copy" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 5.5v-2a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2"/></svg>' +
  '<svg class="code-copy-icon--done" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" aria-hidden="true"><path d="M3 8.5l3.5 3.5L13 4.5"/></svg>';

/** Like `renderMarkdown`, but also returns the index of the headings (with
 * anchorable ids) for the "In this post" column of the public page. */
export async function renderPost(markdown: string, options: RenderOptions = {}): Promise<RenderedPost> {
  return renderPipeline(markdown, options, true);
}

export async function renderMarkdown(markdown: string, options: RenderOptions = {}): Promise<string> {
  return (await renderPipeline(markdown, options, false)).html;
}

async function renderPipeline(markdown: string, options: RenderOptions, withHeadings: boolean): Promise<RenderedPost> {
  // It must stay synchronous with renderer.render() below, with no
  // await in between: markdown-it does not support an async highlight().
  // So the languages cited in the document must already be loaded
  // into the shared highlighter *before* setting the option (see
  // lib/shiki-highlighter.ts for why it is still safe under
  // concurrency — the shared highlighter only grows, it never loses a
  // language already loaded by another request).
  const highlighter = await ensureLanguagesLoaded(markdown);
  renderer.set({ highlight: (code: string, lang: string) => highlightCode(highlighter, code, lang) });
  const env: GalleryEnv & SnippetEnv = {
    galleryLabel: options.galleryLabel,
    galleryIdPrefix: options.idPrefix,
    snippets: snippetMap(options.snippets),
  };
  // markdown-it types `env` as a plain record: the rules below read their own keys
  const rawHtml = renderer.render(markdown, env as unknown as Parameters<typeof renderer.render>[1]);
  const cleanHtml = DOMPurify.sanitize(rawHtml);

  // One DOM parse for the whole pipeline: before, each step did
  // `new JSDOM(...)` and re-serialized (4 parses per render, repeated on every
  // page). Now the transformations mutate the same `document` in place.
  const dom = new JSDOM(`<body>${cleanHtml}</body>`);
  const { document } = dom.window;

  const expandImageLabel = options.expandImageLabel ?? "Ingrandisci";
  wrapSensitiveImages(document, expandImageLabel);
  // Content images not flagged as sensitive: clickable at once
  // for the Lightbox (refinement #1) — the sensitive ones are excluded (they are
  // still <img> inside the wrapper just created above,
  // not removed from the document): they have their own dedicated button, added by
  // wrapSensitiveImages, never the same image clickable directly
  // (otherwise the first click would open the lightbox at once instead of
  // only revealing it).
  // Sensitive tiles of a gallery: the enlarge button carries the
  // same group/index as the image, so the Lightbox can include them.
  document.querySelectorAll(".post-gallery .sensitive-image-wrapper").forEach((w) => {
    const img = w.querySelector("img");
    const btn = w.querySelector(".lightbox-expand-btn");
    const gid = img?.getAttribute("data-gallery");
    const gi = img?.getAttribute("data-gallery-index");
    if (btn && gid && gi) {
      btn.setAttribute("data-gallery", gid);
      btn.setAttribute("data-gallery-index", gi);
    }
  });
  document.querySelectorAll("img").forEach((img) => {
    if (!img.closest(".sensitive-image-wrapper")) {
      img.setAttribute("data-lightbox", "1");
      // The only handler is a global click/keydown listener
      // (LightboxProvider): without tabIndex/role the image stays
      // reachable only by mouse/touch, not by keyboard.
      img.setAttribute("tabindex", "0");
      img.setAttribute("role", "button");
      // A Markdown image with empty alt (`![](url)`) would become a
      // keyboard control with no accessible name — the `alt` alone is no longer
      // enough once it becomes a "button" (bug reported by the
      // Copilot review).
      if (!img.getAttribute("alt")) {
        img.setAttribute("aria-label", expandImageLabel);
      }
    }
    // Raw HTML (dangerouslySetInnerHTML, not React components): no
    // next/image here, but the native lazy loading of the browser is still
    // available without extra JS.
    img.setAttribute("loading", "lazy");
    img.setAttribute("decoding", "async");
    // WebP variants generated at upload + intrinsic sizes (no layout shifts)
    const responsive = responsiveImage(img.getAttribute("src") ?? "");
    if (responsive) {
      img.setAttribute("width", String(responsive.width));
      img.setAttribute("height", String(responsive.height));
      img.setAttribute("srcset", responsive.srcSet);
      img.setAttribute("sizes", "(min-width: 720px) 680px, calc(100vw - 40px)");
    }
  });
  injectCopyButtons(document, options.copyCodeLabel ?? "Copia", options.copiedCodeLabel ?? "Copiato");
  await resolveLinkCards(document);
  if (options.mentions !== false) linkifyMentions(document);
  if (options.wikiLinks) linkifyWikiLinks(document, options.wikiLinks.hrefFor);
  linkifyHashtags(document, options.tags ?? []);
  const headings = withHeadings ? anchorHeadings(document, options.idPrefix) : [];
  if (options.notes && options.notes.length > 0) {
    renderFootnotes(document, options.notes, options.footnoteLabels ?? DEFAULT_FOOTNOTE_LABELS, options.idPrefix);
  }
  insertSnippets(document, env.snippetsUsed ?? []);

  return { html: document.body.innerHTML, headings };
}

/** Plain-text extract for previews (feed cards, meta description):
 * renders to HTML, sanitizes, then also discards the remaining tags. The note markers of
 * note (`[n](#nota-n)` and `[^n]`) are removed so as not to dirty the preview. */
export function excerpt(markdown: string, maxLength = 160): string {
  const stripped = stripSnippetTags(markdown)
    .replace(/\[(\d{1,3})\]\(#nota-\d{1,3}\)/g, "")
    .replace(BARE_NOTE_REF_RE, "");
  const text = DOMPurify.sanitize(renderer.render(stripped), { ALLOWED_TAGS: [] })
    .replace(/\s+/g, " ")
    .trim();
  if (text.length <= maxLength) return text;
  return `${text.slice(0, maxLength).trimEnd()}…`;
}
