import type { Post } from "./types";

/** Search scope: the whole platform or a single blog (Space). */
export type SearchScope =
  | { kind: "portal" }
  | {
      kind: "blog";
      slug: string;
      /** Prefix of internal links, as `BlogLinks.basePath`: `/{slug}`, or `""` for the primary blog in solo mode. */
      basePath: string;
      title?: string;
    };

/** Results shown in the suggestion list. */
export const SEARCH_SUGGESTION_LIMIT = 8;
/** Minimum query length before the backend is queried. */
export const SEARCH_MIN_LENGTH = 2;
/** Maximum query length sent to the backend. */
export const SEARCH_MAX_LENGTH = 100;
/** Wait after the last key press before the request, in milliseconds. */
export const SEARCH_DEBOUNCE_MS = 300;

/** Full results page. The path depends on the scope. */
export function resultsHref(scope: SearchScope, q: string): string {
  const base = scope.kind === "blog" ? `${scope.basePath}/search` : "/search";
  return `${base}?q=${encodeURIComponent(q)}`;
}

/** Href of a single result. `post.permalink` comes from the API as `/{blogSlug}/{postSlug}`
 * or `/post/...`. On the primary blog in solo mode (`basePath` empty), the blog slug is removed
 * from the start, as `BlogLinks.fromPermalink` does. With `basePath` set, the permalink stays unchanged. */
export function resultHref(scope: SearchScope, post: Pick<Post, "permalink">): string {
  const { permalink } = post;
  if (scope.kind !== "blog" || scope.basePath !== "") return permalink;
  const prefix = `/${scope.slug}`;
  return !permalink.startsWith("/post/") && permalink.startsWith(`${prefix}/`) ? permalink.slice(prefix.length) : permalink;
}

/** Normalizes the query: edge spaces removed, maximum length applied. */
export function normalizeQuery(raw: string): string {
  return raw.trim().slice(0, SEARCH_MAX_LENGTH).trimEnd();
}
