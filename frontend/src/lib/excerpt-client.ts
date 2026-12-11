import { stripSnippetTags } from "./snippets";

/** Plain-text excerpt on the client side (no DOMPurify/JSDOM: lib/markdown.ts
 * is `server-only`). Regex approximation, good enough for the previews of
 * feeds rendered in the browser (feed "Seguiti", profile tab). */
export function excerptClient(markdown: string, maxLength = 160): string {
  const text = stripSnippetTags(markdown)
    .replace(/```[\s\S]*?```/g, " ")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, " ")
    .replace(/\[(\d{1,3})\]\(#nota-\d{1,3}\)/g, "")
    .replace(/\[\^\d{1,3}\]/g, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/[#>*_`~|]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  return text.length <= maxLength ? text : `${text.slice(0, maxLength).trimEnd()}…`;
}
