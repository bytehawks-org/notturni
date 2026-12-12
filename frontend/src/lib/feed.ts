import "server-only";

import { excerpt } from "./markdown";
import { siteUrl, spaceAbsoluteUrl } from "./site";
import type { Post } from "./types";

/** RSS 2.0 / Atom 1.0 (explicit request): platform feeds
 * (`app/feed.xml`, `app/atom.xml`) and blog feeds (`app/[blogSlug]/feed.xml`,
 * `.../atom.xml`). See the route handlers in `app/`. Only XML escaping and
 * formatting here: the data is already filtered for public visibility by the same
 * endpoints used by the rest of the site (`getPublicFeed`/`getPublicBlogPosts`).
 * Only title + excerpt for each entry, not the full content: a post
 * may have images flagged as sensitive (blurred via CSS on the page, a
 * trick that feed readers do not apply). The excerpt is plain text,
 * so there is no risk of showing them without a warning. */

const FEED_ITEM_LIMIT_CHARS = 400;

function escapeXml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;");
}

export interface FeedMeta {
  title: string;
  description: string;
  /** Absolute URL of the HTML page this feed represents. */
  link: string;
  /** Absolute URL of the feed itself (self-link, required by many validators). */
  feedUrl: string;
  language: string;
}

export interface FeedItem {
  title: string;
  link: string;
  description: string;
  guid: string;
  pubDate: string | null;
  author: string | null;
}

/** Short plain-text summary of a post: the trimmed subtitle when present, otherwise the
 * excerpt of the content. Used for feed descriptions, meta description, Open Graph and JSON-LD. */
export function postSummary(post: Pick<Post, "subtitle" | "content">, limit = 160): string {
  const subtitle = post.subtitle?.trim();
  return subtitle ? subtitle : excerpt(post.content, limit);
}

/** A post to a feed entry: only title and excerpt, never the full Markdown.
 * See the note at the top of the file for the reason. */
/** The Space of `slug` with its active personal domain from `getSpaceDomains`, for [`postToFeedItem`]. */
export function spaceOf(slug: string, domains: Map<string, string>): { slug: string; custom_domain: string | null } {
  return { slug, custom_domain: domains.get(slug) ?? null };
}

/** `blog`: the Space of the post, when known. With an active personal domain the link points there; the
 * `guid` stays the portal address, so feed readers do not see the items as new when a domain is added. */
export function postToFeedItem(post: Post, blog?: { slug: string; custom_domain?: string | null } | null): FeedItem {
  return {
    title: post.title,
    link: spaceAbsoluteUrl(blog, post.permalink),
    description: postSummary(post, FEED_ITEM_LIMIT_CHARS),
    guid: `${siteUrl()}${post.permalink}`,
    pubDate: post.published_at,
    author: post.author_display_name,
  };
}

export function buildRss(meta: FeedMeta, items: FeedItem[]): string {
  const itemsXml = items
    .map(
      (item) => `
    <item>
      <title>${escapeXml(item.title)}</title>
      <link>${escapeXml(item.link)}</link>
      <guid isPermaLink="true">${escapeXml(item.guid)}</guid>
      ${item.pubDate ? `<pubDate>${new Date(item.pubDate).toUTCString()}</pubDate>` : ""}
      ${item.author ? `<dc:creator>${escapeXml(item.author)}</dc:creator>` : ""}
      <description>${escapeXml(item.description)}</description>
    </item>`
    )
    .join("");

  return `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <channel>
    <title>${escapeXml(meta.title)}</title>
    <link>${escapeXml(meta.link)}</link>
    <description>${escapeXml(meta.description)}</description>
    <language>${escapeXml(meta.language)}</language>
    <atom:link href="${escapeXml(meta.feedUrl)}" rel="self" type="application/rss+xml" />${itemsXml}
  </channel>
</rss>
`;
}

export function buildAtom(meta: FeedMeta, items: FeedItem[]): string {
  const mostRecent = items.find((i) => i.pubDate)?.pubDate;
  const updated = mostRecent ? new Date(mostRecent).toISOString() : new Date().toISOString();

  const entriesXml = items
    .map((item) => {
      const entryUpdated = item.pubDate ? new Date(item.pubDate).toISOString() : updated;
      return `
  <entry>
    <title>${escapeXml(item.title)}</title>
    <link href="${escapeXml(item.link)}" />
    <id>${escapeXml(item.guid)}</id>
    <updated>${entryUpdated}</updated>
    ${item.author ? `<author><name>${escapeXml(item.author)}</name></author>` : ""}
    <summary>${escapeXml(item.description)}</summary>
  </entry>`;
    })
    .join("");

  return `<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>${escapeXml(meta.title)}</title>
  <link href="${escapeXml(meta.link)}" />
  <link href="${escapeXml(meta.feedUrl)}" rel="self" />
  <id>${escapeXml(meta.link)}</id>
  <updated>${updated}</updated>${entriesXml}
</feed>
`;
}

export const FEED_HEADERS = {
  rss: { "Content-Type": "application/rss+xml; charset=utf-8" },
  atom: { "Content-Type": "application/atom+xml; charset=utf-8" },
} as const;
