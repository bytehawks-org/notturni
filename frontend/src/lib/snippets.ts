// Snippet short-tags `[[noct:name]]`, `[[noct:name:value]]`, `[[noct:name:k=v,...]]`. The backend
// (`snippets` module) expands them and sends the results with the post/page (`snippets` field); here
// we only find the tags in the Markdown, with the same rules as `noct_markdown::snippet`:
// - the WYSIWYG editor may save the brackets and the punctuation with a backslash
//   (`\[\[noct:latest\_posts\]\]`): the canonical form has no Markdown escapes;
// - tags inside code (blocks and inline) are text.

import type { SnippetResult } from "./types";

const TAG_RE = /(?:\\?\[){2}noct:((?:[^\][\n\\]|\\[^\n]){1,400}?)(?:\\?\]){2}/g;
const CODE_SPAN_RE = /(`+)[\s\S]*?[^`]\1(?!`)|(`+)[^`]\2(?!`)/g;

/** Removes the backslash of the Markdown escapes (before ASCII punctuation). */
export function unescapeMarkdown(raw: string): string {
  return raw.replace(/\\([!-/:-@[-`{-~])/g, "$1");
}

/** Canonical form of a tag body (the text after `noct:`). */
export function canonicalSnippetTag(body: string): string {
  return `[[noct:${unescapeMarkdown(body)}]]`;
}

/** Replaces the tags of an inline Markdown fragment, outside code spans. `replace` returns the
 * new text, or `null` to keep the tag as it is. */
export function replaceSnippetTags(inline: string, replace: (canonical: string) => string | null): string {
  if (!inline.includes("noct:")) return inline;
  const swap = (part: string) =>
    part.replace(TAG_RE, (whole: string, body: string) => replace(canonicalSnippetTag(body)) ?? whole);
  let out = "";
  let last = 0;
  for (const m of inline.matchAll(CODE_SPAN_RE)) {
    out += swap(inline.slice(last, m.index)) + m[0];
    last = (m.index ?? 0) + m[0].length;
  }
  return out + swap(inline.slice(last));
}

/** The Markdown without the tags outside fenced code (excerpts and previews). */
export function stripSnippetTags(markdown: string): string {
  if (!markdown.includes("noct:")) return markdown;
  return markdown
    .split(/(^```[\s\S]*?^```[ \t]*$)/m)
    .map((part, i) => (i % 2 === 1 ? part : replaceSnippetTags(part, () => "")))
    .join("");
}

/** Results by canonical tag: only the ones that worked (a failed tag stays visible as text). */
export function snippetMap(results: SnippetResult[] | undefined): Map<string, SnippetResult> | undefined {
  if (!results || results.length === 0) return undefined;
  return new Map(results.filter((r) => !r.error).map((r) => [r.tag, r]));
}

/** Placeholder of the n-th expanded tag inside the rendered text: private-use characters that
 * Markdown, linkify and the sanitizer leave alone. */
export const PLACEHOLDER_RE = /(\d+)/g;

export function placeholder(n: number): string {
  return `${n}`;
}
