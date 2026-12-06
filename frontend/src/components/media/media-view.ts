import { type SensitivityCategory, isMediaSensitive } from "@/lib/content-media";
import type { MediaUsage, MediaUsageKind } from "@/lib/types";

/** A media file as the manager shows it. The blog-scoped and the user-wide lists both map to this. */
export interface ManagerMedia {
  id: string;
  url: string;
  content_type: string;
  size_bytes: number;
  alt_text: string;
  title: string;
  caption: string | null;
  categories: SensitivityCategory[];
  is_sensitive: boolean;
  uploader_username: string | null;
  created_at: string;
  /** Earliest published_at of the published posts that use the file; null or absent when none. */
  first_used_at?: string | null;
  used_in: MediaUsage[];
  /** Own tags of the file (at most MAX_MEDIA_TAGS). */
  tags?: string[];
  /** Tags of the posts that use the file, read-only in the manager. */
  inherited_tags?: string[];
  /** Blog that owns the file: the scope of every action on it. */
  blog_slug: string;
  blog_title: string | null;
}

/** Maximum number of own tags per image. Keep in sync with the API limit. */
export const MAX_MEDIA_TAGS = 5;
const MAX_MEDIA_TAG_LENGTH = 30;

/**
 * Same rule as the API (`normalize_tag` in noct-posts): lower case, no leading `#`, spaces and `_`
 * become hyphens, only `a-z0-9` with single hyphens, at most 30 characters. Invalid values become null.
 */
export function normalizeMediaTag(raw: string): string | null {
  const tag = raw.trim().replace(/^#+/, "").toLowerCase().replace(/_/g, " ").split(/\s+/).filter(Boolean).join("-");
  return tag.length <= MAX_MEDIA_TAG_LENGTH && /^[a-z0-9]+(-[a-z0-9]+)*$/.test(tag) ? tag : null;
}

/**
 * Adds a tag typed by the user. Returns the same array when the value is empty, too long,
 * already present or the limit is reached, so callers can compare references.
 */
export function addMediaTag(tags: readonly string[], raw: string): string[] {
  const tag = normalizeMediaTag(raw);
  if (tag === null || tags.includes(tag) || tags.length >= MAX_MEDIA_TAGS) return tags as string[];
  return [...tags, tag];
}

/** True when both lists hold the same tags in the same order. */
export function sameTags(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((tag, i) => tag === b[i]);
}

export type MediaFilter = "all" | "unused" | "no-alt" | "sensitive";
export type MediaSort = "date-desc" | "date-asc" | "size-desc" | "size-asc";

/** A media file is locked while any content still cites it: it cannot be deleted. */
export function isLocked(media: Pick<ManagerMedia, "used_in">): boolean {
  return media.used_in.length > 0;
}

/** The last path segment of the file URL, shown in the panel and searched by the text filter. */
export function fileNameOf(url: string): string {
  const clean = url.split(/[?#]/)[0] ?? url;
  return clean.split("/").pop() ?? clean;
}

/** Markdown image snippet for the editor, with the alt text as the description. */
export function markdownOf(media: Pick<ManagerMedia, "url" | "alt_text">): string {
  const alt = media.alt_text.replace(/[[\]\\]/g, "\\$&");
  return `![${alt}](${media.url})`;
}

export interface MediaQuery {
  search: string;
  filter: MediaFilter;
  /** Blog slug, or null for every blog. */
  blogSlug: string | null;
  sort: MediaSort;
}

/** Applies search, filter, blog and sort. Returns a new array; the input is not changed. */
export function applyMediaQuery(items: readonly ManagerMedia[], query: MediaQuery): ManagerMedia[] {
  const needle = query.search.trim().toLowerCase();
  const filtered = items.filter((m) => {
    if (query.blogSlug !== null && m.blog_slug !== query.blogSlug) return false;
    if (query.filter === "unused" && isLocked(m)) return false;
    if (query.filter === "no-alt" && m.alt_text.trim() !== "") return false;
    if (query.filter === "sensitive" && !isMediaSensitive(m)) return false;
    if (needle === "") return true;
    return [m.title, m.alt_text, fileNameOf(m.url)].some((field) => field.toLowerCase().includes(needle));
  });
  return filtered.sort(comparatorOf(query.sort));
}

function comparatorOf(sort: MediaSort): (a: ManagerMedia, b: ManagerMedia) => number {
  switch (sort) {
    case "date-asc":
      return (a, b) => a.created_at.localeCompare(b.created_at);
    case "size-desc":
      return (a, b) => b.size_bytes - a.size_bytes;
    case "size-asc":
      return (a, b) => a.size_bytes - b.size_bytes;
    case "date-desc":
      return (a, b) => b.created_at.localeCompare(a.created_at);
  }
}

/** Translation key suffix for a usage kind. Every kind listed in `MediaUsageKind` has a key. */
export function usageLabelKey(kind: MediaUsageKind): string {
  return `usage.${kind}`;
}

/** Ids of the selectable media: unused, and in a blog the viewer can write to. */
export function selectableIds(items: readonly ManagerMedia[], writableSlugs: ReadonlySet<string>): string[] {
  return items.filter((m) => !isLocked(m) && writableSlugs.has(m.blog_slug)).map((m) => m.id);
}

/** Groups ids by blog slug, because the bulk delete endpoint works on one blog at a time. */
export function groupIdsByBlog(items: readonly ManagerMedia[], ids: ReadonlySet<string>): Map<string, string[]> {
  const groups = new Map<string, string[]>();
  for (const m of items) {
    if (!ids.has(m.id)) continue;
    groups.set(m.blog_slug, [...(groups.get(m.blog_slug) ?? []), m.id]);
  }
  return groups;
}

/** Date that places a file in time: its first usage in a published post, else its upload date. */
export function mediaDate(media: Pick<ManagerMedia, "created_at" | "first_used_at">): string {
  return media.first_used_at ?? media.created_at;
}
