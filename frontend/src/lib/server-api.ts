import "server-only";

import { headers } from "next/headers";
import { getLocale } from "next-intl/server";

import { AccessRequiredError, isAccessRequired } from "./access-required";
import { REVALIDATE_SECONDS, revalidateTags } from "./revalidate";
import { isSolo } from "./site";
import type {
  DomainMapping,
  ArchiveResult,
  Backlink,
  BibliographyEntry,
  Blog,
  BlogConfig,
  Category,
  Interest,
  GraphData,
  InstanceConfig,
  LayoutDraft,
  LayoutResponse,
  LegalLink,
  LinkBibliographyEntry,
  MediaBibliographyEntry,
  DocVersion,
  DocVersionPage,
  OutlineNode,
  Page,
  Post,
  PostTranslationSummary,
  Profile,
  Publication,
  PublicationDetail,
  PublicBlog,
  PublicComment,
  PublicUser,
  SeoSite,
  SitemapPage,
  SpaceSitemap,
  TrendingTag,
} from "./types";

// Server-rendered pages (Server Components) run in the
// Node.js process of the container: unlike the browser, they do not reach the
// backend on the published port but by service name on the compose network
// (see NOCT_BACKEND_INTERNAL_URL in compose.yaml). NEXT_PUBLIC_API_URL stays
// for client-side code (lib/api.ts): the two URLs are not the same thing.
const BACKEND_INTERNAL_URL =
  process.env.NOCT_BACKEND_INTERNAL_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8000";

/** For the content of a `members` blog, the backend answers an anonymous request with 401 `access_required`. With
 * `gate` pages that can show an `AccessGate` receive `AccessRequiredError`; without it, the content counts as
 * "not found" (404), as before: feed, sitemap, search, bibliographies and other pages stay 404. */
export interface GateOption {
  gate?: boolean;
}

/** `true` if `res` is a 401 `access_required` and the caller wants `null`; with `gate` it throws the error. */
async function accessRequiredAsNull(res: Response, gate: boolean | undefined): Promise<boolean> {
  if (!(await isAccessRequired(res))) return false;
  if (gate) throw new AccessRequiredError("login");
  return true;
}

/** Fetches a public post from its permalink /{blogSlug}/{postSlug}.
 * Returns null if not found or not publicly visible (404 from the backend);
 * with `gate` throws `AccessRequiredError` if the blog is
 * `members` (401 `access_required`); without it, `null` — any other error is propagated. */
export async function getPublicPostByPermalink(
  blogSlug: string,
  postSlug: string,
  { gate }: GateOption = {}
): Promise<Post | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${blogSlug}/posts/${postSlug}`, {
    // Cached with a time window and tags: the backend invalidates `post:…` and
    // `blog:…` on publish/update (see lib/revalidate.ts). Without the webhook,
    // the post still becomes consistent within REVALIDATE_SECONDS.
    next: {
      revalidate: REVALIDATE_SECONDS,
      tags: [
        revalidateTags.post(blogSlug, postSlug),
        revalidateTags.blog(blogSlug),
        revalidateTags.feed(),
      ],
    },
  });
  if (await accessRequiredAsNull(res, gate)) return null;
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero del post.`);
  return (await res.json()) as Post;
}

/** Post of a preview token (`/anteprima/{token}`), whatever its status; `null` if the token is not valid or has
 * expired. Never cached: the preview must show the last saved text. */
export async function getPostPreview(token: string): Promise<Post | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/post-previews/${encodeURIComponent(token)}`, { cache: "no-store" });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero dell'anteprima.`);
  return (await res.json()) as Post;
}

/** Public static page of a blog, from the permalink /{blogSlug}/pagina/{pageSlug}
 * (CLAUDE.md #1, opt-in feature — see Blog.static_pages_enabled). `null` if
 * not found or not published (404). */
export async function getPublicPage(
  blogSlug: string,
  pageSlug: string,
  locale: string
): Promise<Page | null> {
  const res = await fetch(
    `${BACKEND_INTERNAL_URL}/api/v1/blogs/${blogSlug}/pages/${pageSlug}?locale=${locale}`,
    {
      next: {
        revalidate: REVALIDATE_SECONDS,
        tags: [revalidateTags.blogPage(blogSlug, pageSlug), revalidateTags.blog(blogSlug)],
      },
    }
  );
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della pagina.`);
  return (await res.json()) as Page;
}

/** Public static page of the main site, dedicated permalink
 * /p/{slug} (not tied to a blog — see backend/API.md). `null` if not
 * found or not published (404). */
export async function getPublicPlatformPage(slug: string, locale: string): Promise<Page | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/pages/${slug}?locale=${locale}`, {
    next: {
      revalidate: REVALIDATE_SECONDS,
      tags: [revalidateTags.platformPage(slug), revalidateTags.platformPages()],
    },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della pagina.`);
  return (await res.json()) as Page;
}

/** All published static pages of the main site, in the default
 * language — used by `app/sitemap.ts`. The i18n routing is not yet
 * built on the frontend (CLAUDE.md #1), hence the fixed language. */
export async function getPublicPlatformPages(): Promise<Page[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/pages?locale=it`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.platformPages()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle pagine di piattaforma.`);
  return (await res.json()) as Page[];
}

const PUBLIC_CONFIG_REVALIDATE_SECONDS = 5;

/** `GET /api/v1/config` read on the server. Short window: before the first registration the primary slug is null, and
 * a module switched on or off from the admin should show within seconds. `null` if the request fails. */
async function getPublicConfig(): Promise<Partial<InstanceConfig> | null> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/config`, {
      next: { revalidate: PUBLIC_CONFIG_REVALIDATE_SECONDS },
    });
    if (!res.ok) return null;
    return (await res.json()) as Partial<InstanceConfig>;
  } catch {
    return null;
  }
}

/** Slug of the instance's primary blog (`primary_blog_slug` of `GET /api/v1/config`). `null` in platform mode,
 * if not set, or if the request fails (the site stays usable without it). */
export async function getPrimaryBlogSlug(): Promise<string | null> {
  if (!isSolo()) return null;
  return (await getPublicConfig())?.primary_blog_slug ?? null;
}

/** Active optional modules (`modules` of `GET /api/v1/config`). `null` if unknown (request failed, older backend):
 * then nothing is hidden. */
export async function getActiveModules(): Promise<string[] | null> {
  return (await getPublicConfig())?.modules ?? null;
}

/** Whether an optional module is active. Unknown list (see `getActiveModules`): `true`, the page works as before and
 * the backend answers 404 for the routes of a module that is off. */
export async function isModuleActive(name: string): Promise<boolean> {
  const modules = await getActiveModules();
  return modules === null || modules.includes(name);
}

/** Public detail of a blog. `null` if not found or not visible (404). With `gate` throws `AccessRequiredError` if the
 * blog exists but requires login (`members`, 401 `access_required`); without it, `null`. */
export async function getPublicBlog(slug: string, { gate }: GateOption = {}): Promise<Blog | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (await accessRequiredAsNull(res, gate)) return null;
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero del blog.`);
  return (await res.json()) as Blog;
}

/** Published posts of a blog, newest first — for its public homepage (`/{blogSlug}`). No session header:
 * the request is always anonymous, so it is cacheable. For a `members` blog the backend answers 401
 * `access_required`, and with `gate` the function throws `AccessRequiredError`: the page shows an `AccessGate` that loads the content
 * from the browser with the JWT in memory. `private` stays 404. */
export async function getPublicBlogPosts(slug: string, { gate }: GateOption = {}): Promise<Post[] | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/posts`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (await accessRequiredAsNull(res, gate)) return null;
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero dei post del blog.`);
  return (await res.json()) as Post[];
}

/** Automatic bibliography of the blog: all notes of the published posts. */
export async function getBlogBibliography(slug: string): Promise<BibliographyEntry[] | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/bibliography`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della bibliografia.`);
  return (await res.json()) as BibliographyEntry[];
}

/** CLAUDE.md #4: same as above, for the media (images) cited in published posts. */
export async function getBlogMediaBibliography(slug: string): Promise<MediaBibliographyEntry[] | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/media-bibliography`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della bibliografia dei media.`);
  return (await res.json()) as MediaBibliographyEntry[];
}

/** CLAUDE.md #4: same as above, for the links cited in published posts. */
export async function getBlogLinksBibliography(slug: string): Promise<LinkBibliographyEntry[] | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/links-bibliography`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della bibliografia dei link.`);
  return (await res.json()) as LinkBibliographyEntry[];
}

/** Query of one archive page: search, period, page, and for the bibliography `kind` and `sort`. */
export interface ArchivePageQuery {
  q?: string;
  year?: number | null;
  month?: number | null;
  page?: number;
  page_size?: number;
  kind?: string;
  sort?: string;
}

async function getArchivePage<T>(slug: string, section: string, query: ArchivePageQuery, what: string): Promise<ArchiveResult<T> | null> {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined && value !== null && value !== "") params.set(key, String(value));
  }
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/${section}/page?${params}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero ${what}.`);
  return (await res.json()) as ArchiveResult<T>;
}

/** One page of the bibliography, searched and filtered on the server. */
export const getBlogBibliographyPage = (slug: string, query: ArchivePageQuery) =>
  getArchivePage<BibliographyEntry>(slug, "bibliography", query, "della bibliografia");

/** One page of the media bibliography, searched and filtered on the server. */
export const getBlogMediaBibliographyPage = (slug: string, query: ArchivePageQuery) =>
  getArchivePage<MediaBibliographyEntry>(slug, "media-bibliography", query, "della bibliografia dei media");

/** One page of the links bibliography, searched on the server and ordered by host (largest groups first). */
export const getBlogLinksBibliographyPage = (slug: string, query: ArchivePageQuery) =>
  getArchivePage<LinkBibliographyEntry>(slug, "links-bibliography", query, "della bibliografia dei link");

/** Block layout of a Space page (visual builder, `layouts` module). `null` when the page has no saved
 * layout, when the module is off or the Space is not visible: the caller shows the default page. */
export async function getSpaceLayout(slug: string, page = "home"): Promise<LayoutResponse | null> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/layouts/${page}`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
    });
    if (!res.ok) return null;
    const out = (await res.json()) as LayoutResponse;
    return out.layout ? out : null;
  } catch {
    return null;
  }
}

/** Block layout of a platform page; `null` as in `getSpaceLayout`. Tag `feed`: the backend invalidates it on save. */
export async function getPlatformLayout(page = "home"): Promise<LayoutResponse | null> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/layouts/${page}`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
    });
    if (!res.ok) return null;
    const out = (await res.json()) as LayoutResponse;
    return out.layout ? out : null;
  } catch {
    return null;
  }
}

/** Query parameter of the live preview of the builder: the token of a draft. */
export const LAYOUT_PREVIEW_PARAM = "layout_preview";

/** The draft of a preview token when it is for this very page (`blog` null = platform), else null.
 * Never cached: the draft changes at every edit of the builder. */
export async function getLayoutPreview(token: string | undefined, page: string, blog: string | null): Promise<LayoutResponse | null> {
  if (!token || !/^[0-9a-f]{64}$/.test(token)) return null;
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/layouts/previews/${token}`, { cache: "no-store" });
    if (!res.ok) return null;
    const draft = (await res.json()) as LayoutDraft;
    if (draft.page !== page || draft.blog !== blog) return null;
    return { page, layout: draft.layout, snippets: draft.snippets, updated_at: null };
  } catch {
    return null;
  }
}

/** The layout of a page: the preview draft when `preview` is a valid token for it, else the saved one. */
export async function getPageLayout(page: string, blog: string | null, preview?: string): Promise<LayoutResponse | null> {
  const draft = await getLayoutPreview(preview, page, blog);
  if (draft) return draft;
  return blog ? getSpaceLayout(blog, page) : getPlatformLayout(page);
}

/** Multi-blog feed for the homepage: published posts of all blogs, newest first. */
export async function getPublicFeed(
  options: { locale?: string; tag?: string; category?: string; limit?: number; offset?: number } = {}
): Promise<Post[]> {
  const params = new URLSearchParams();
  if (options.locale) params.set("locale", options.locale);
  if (options.tag) params.set("tag", options.tag);
  if (options.category) params.set("category", options.category);
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  const qs = params.toString();
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/feed/posts${qs ? `?${qs}` : ""}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero del feed.`);
  return (await res.json()) as Post[];
}

/** Public directory of indexable blogs (`GET /api/v1/blogs`, mockup
 * 4a/4c): search `q`, `locale` filter, sorting `active|new|followers`,
 * with post and follower counts. Tag `feed` (changes with posts, follows and blogs):
 * relies on the time window `REVALIDATE_SECONDS`. */
export async function getPublicBlogs(
  options: { limit?: number; offset?: number; q?: string; locale?: string; sort?: "active" | "new" | "followers" } = {}
): Promise<PublicBlog[]> {
  const params = new URLSearchParams();
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  if (options.q) params.set("q", options.q);
  if (options.locale) params.set("locale", options.locale);
  if (options.sort) params.set("sort", options.sort);
  const qs = params.toString();
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs${qs ? `?${qs}` : ""}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della directory dei blog.`);
  return (await res.json()) as PublicBlog[];
}

/** Public list of the current interests ("user interests" block,
 * `GET /api/v1/interests`) — used by the server pages (user directory,
 * public profile) to resolve the canonical keys into labels. */
export async function getPublicInterests(): Promise<Interest[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/interests`, {
    next: { revalidate: REVALIDATE_SECONDS },
  });
  if (!res.ok) return [];
  return (await res.json()) as Interest[];
}

/** The API answered 429 to a search: the pages tell it apart from the other errors. */
export class SearchRateLimitedError extends Error {
  constructor() {
    super("Errore 429 nella ricerca.");
    this.name = "SearchRateLimitedError";
  }
}

/** Search fetch: forwards `x-forwarded-for` as it is, without adding values, so that the API
 * rate-limits requests per visitor and not per frontend process (see NOCT_TRUSTED_PROXIES).
 * The header is trusted only if the reverse proxy in front of the frontend rewrites it. It contains an IP
 * (personal data): do not log it. */
async function fetchSearch(url: string): Promise<Response> {
  const forwardedFor = (await headers()).get("x-forwarded-for");
  // Errors of the backend follow `Accept-Language`: send the UI language (the other fetches of this file
  // are cached public reads, whose responses do not depend on the language of the messages).
  const requestHeaders: Record<string, string> = { "accept-language": await getLocale() };
  if (forwardedFor) requestHeaders["x-forwarded-for"] = forwardedFor;
  const res = await fetch(url, { cache: "no-store", headers: requestHeaders });
  if (res.status === 429) throw new SearchRateLimitedError();
  return res;
}

/** Global search (`GET /api/v1/search/posts`): title/content among the posts
 * published on every public blog. No cache: `q` changes at every
 * request, caching per query would give no benefit (`cache: "no-store"`,
 * like the authenticated/interactive fetches already present elsewhere). */
export async function searchPosts(
  q: string,
  options: { limit?: number; offset?: number } = {}
): Promise<Post[]> {
  const params = new URLSearchParams({ q });
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  const res = await fetchSearch(`${BACKEND_INTERNAL_URL}/api/v1/search/posts?${params.toString()}`);
  if (!res.ok) throw new Error(`Errore ${res.status} nella ricerca.`);
  return (await res.json()) as Post[];
}

/** Search limited to a single blog (`GET /api/v1/blogs/{slug}/search`) —
 * used by the search page on the blog subdomain. */
export async function searchBlogPosts(
  slug: string,
  q: string,
  options: { limit?: number; offset?: number } = {}
): Promise<Post[] | null> {
  const params = new URLSearchParams({ q });
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  const res = await fetchSearch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/search?${params.toString()}`);
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nella ricerca.`);
  return (await res.json()) as Post[];
}

/** Languages with at least one public post, with count — for the language
 * pills of the homepage (up to 5, most frequent first: see
 * modules/discovery). */
export async function getFeedLocales(): Promise<{ locale: string; count: number }[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/feed/locales`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle lingue del feed.`);
  return (await res.json()) as { locale: string; count: number }[];
}

/** Most used tags among the recently published posts, for the "trending" section of the homepage. */
export async function getTrendingTags(
  options: { days?: number; limit?: number } = {}
): Promise<TrendingTag[]> {
  const params = new URLSearchParams();
  if (options.days) params.set("days", String(options.days));
  if (options.limit) params.set("limit", String(options.limit));
  const qs = params.toString();
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/feed/trending${qs ? `?${qs}` : ""}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle tendenze.`);
  return (await res.json()) as TrendingTag[];
}

export interface CrawlDirectives {
  search_disallow: string[];
  ai_disallow: string[];
  ai_user_agents: string[];
}

/** Paths to exclude in robots.txt (`app/robots.ts`), computed by the
 * backend from the opt-ins for crawlers of
 * blog/post — see Blog.search_indexing_enabled/ai_crawling_enabled. */
export async function getCrawlDirectives(): Promise<CrawlDirectives> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/seo/crawl-directives`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle direttive crawler.`);
  return (await res.json()) as CrawlDirectives;
}

export interface SitemapEntries {
  blogs: { slug: string; updated_at: string }[];
  posts: { permalink: string; updated_at: string }[];
}

/** Entries for `sitemap.xml` (`app/sitemap.ts`): only blogs/posts that are actually
 * indexable — same criterion as `getCrawlDirectives` above (see
 * crates/noct-posts/src/seo.rs). */
export async function getSitemapEntries(): Promise<SitemapEntries> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/seo/sitemap-entries`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle voci della sitemap.`);
  return (await res.json()) as SitemapEntries;
}

/** Translations (`translation_group_id` family) of a public post — for the
 * "Italiano · English" links in the sidebar of the post (mockup 1a). */
export async function getPublicPostTranslations(postId: string): Promise<PostTranslationSummary[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/posts/${postId}/translations`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle traduzioni del post.`);
  return (await res.json()) as PostTranslationSummary[];
}

/** Index (tree) of a wiki/docs space in the `locale` language: only the published pages. */
export async function getPublicOutline(blogSlug: string, locale?: string): Promise<OutlineNode[]> {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : "";
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${blogSlug}/outline${query}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(blogSlug)] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero dell'indice dello spazio.`);
  return (await res.json()) as OutlineNode[];
}

/** Versions of the documentation of a wiki/docs Space (empty on error: the selector simply does not appear). */
export async function getPublicVersions(blogSlug: string): Promise<DocVersion[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${blogSlug}/versions`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(blogSlug)] },
  });
  if (!res.ok) return [];
  return (await res.json()) as DocVersion[];
}

/** Index of a version in `locale`; `null` if the version does not exist. */
export async function getPublicVersionOutline(blogSlug: string, version: string, locale?: string): Promise<OutlineNode[] | null> {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : "";
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${blogSlug}/versions/${encodeURIComponent(version)}/outline${query}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(blogSlug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero dell'indice della versione.`);
  return (await res.json()) as OutlineNode[];
}

/** A page of a version by slug; `null` if the version or the page does not exist. */
export async function getPublicVersionPage(blogSlug: string, version: string, page: string, locale?: string): Promise<DocVersionPage | null> {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : "";
  const res = await fetch(
    `${BACKEND_INTERNAL_URL}/api/v1/blogs/${blogSlug}/versions/${encodeURIComponent(version)}/pages/${encodeURIComponent(page)}${query}`,
    { next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(blogSlug)] } },
  );
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della pagina della versione.`);
  return (await res.json()) as DocVersionPage;
}

/** Pages of the same space that link to the post with a `[[link]]` (wiki/docs spaces). */
export async function getPublicBacklinks(postId: string): Promise<Backlink[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/posts/${postId}/backlinks`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero dei backlink del post.`);
  return (await res.json()) as Backlink[];
}

/** Palette/typography of the blog (`GET /blogs/{slug}/config`, public for
 * public blogs) — applied to the root of the blog pages (mockup 3f). */
export async function getPublicBlogConfig(slug: string): Promise<BlogConfig | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/config`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (!res.ok) return null;
  return (await res.json()) as BlogConfig;
}

/** Link map of a blog (`GET /blogs/{slug}/graph`). `null` if the owner did not
 * enable it or the blog is not visible (the backend answers 404): the page `/{slug}/mappa` does not exist in that case. */
export async function getPublicBlogGraph(slug: string): Promise<GraphData | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${encodeURIComponent(slug)}/graph?limit=800`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (!res.ok) return null;
  return (await res.json()) as GraphData;
}

/** Public user directory (`GET /api/v1/users`): search `q`
 * (username/public name/bio), `locale` filter (native language), sorting
 * `new|followers` — same schema as `getPublicBlogs`. Already excludes, on the
 * backend side, inactive/anonymized accounts and those who opted out of the
 * (`User.directory_listed`). */
export async function getPublicUsers(
  options: {
    limit?: number;
    offset?: number;
    q?: string;
    locale?: string;
    interest?: string;
    sort?: "new" | "followers";
  } = {}
): Promise<PublicUser[]> {
  const params = new URLSearchParams();
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  if (options.q) params.set("q", options.q);
  if (options.locale) params.set("locale", options.locale);
  if (options.interest) params.set("interest", options.interest);
  if (options.sort) params.set("sort", options.sort);
  const qs = params.toString();
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users${qs ? `?${qs}` : ""}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della directory degli utenti.`);
  return (await res.json()) as PublicUser[];
}

/** Public profile (mockup 3e, `GET /users/{username}`, no authentication
 * required on the backend side): renders both the `<meta>` tags (layout.tsx) and the
 * content of the `/u/{username}` page itself. Tag `user:{username}`:
 * the backend invalidates it on profile, avatar, social link, custom domain,
 * follow and user comment changes. */
export async function getPublicUserProfile(username: string): Promise<Profile | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero del profilo.`);
  return (await res.json()) as Profile;
}

/** Public posts/blogs/comments signed with the username, and followers — used
 * by the public profile tab `/u/{username}` (mockup 3e). Like
 * `getPublicUserProfile`: no authentication required; posts and blogs
 * also carry the `feed` tag, because they change at every post edit. */
export async function getPublicUserPosts(username: string): Promise<Post[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}/posts`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username), revalidateTags.feed()] },
  });
  if (!res.ok) return [];
  return (await res.json()) as Post[];
}

export async function getPublicUserBlogs(username: string): Promise<Blog[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}/blogs`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username), revalidateTags.feed()] },
  });
  if (!res.ok) return [];
  return (await res.json()) as Blog[];
}

export async function getPublicUserComments(username: string): Promise<PublicComment[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}/comments`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username)] },
  });
  if (!res.ok) return [];
  return (await res.json()) as PublicComment[];
}

/** Public follower list of a user. `private` is true when the user keeps the list private
 * (`403` with `code: "follow_lists_private"`): the page shows a notice, not an error. */
export interface PublicUserFollowers {
  private: boolean;
  usernames: string[];
}

export async function getPublicUserFollowers(username: string): Promise<PublicUserFollowers> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}/followers`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username)] },
  });
  if (res.status === 403) {
    const body: unknown = await res
      .clone()
      .json()
      .catch(() => null);
    if (typeof body === "object" && body !== null && (body as { code?: unknown }).code === "follow_lists_private") {
      return { private: true, usernames: [] };
    }
  }
  if (!res.ok) return { private: false, usernames: [] };
  const rows = (await res.json()) as { username: string }[];
  return { private: false, usernames: rows.map((r) => r.username) };
}

export interface PlatformFooter {
  column1: string | null;
  column2: string | null;
  column3: string | null;
  bottom_bar: string | null;
}

/** Platform footer (raw Markdown, not yet rendered), shown
 * on every public platform page and on every blog. Public, one shared
 * invalidation tag (not per blog). */
export async function getPlatformFooter(): Promise<PlatformFooter> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/footer`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.platformFooter()] },
  });
  if (!res.ok) return { column1: null, column2: null, column3: null, bottom_bar: null };
  return (await res.json()) as PlatformFooter;
}

/** Published legal documents (privacy, cookie) in the requested language or the best available one: footer
 * links. On error, no link: never a page error. */
export async function getPublicLegalLinks(locale: string): Promise<LegalLink[]> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/legal/public?locale=${encodeURIComponent(locale)}`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.platformPages()] },
    });
    return res.ok ? ((await res.json()) as LegalLink[]) : [];
  } catch {
    return [];
  }
}

/** A site page in the first available language among those given, then among its published translations.
 * Also returns the list of languages in which it exists, for the selector. */
export async function getPublicPlatformPageForLocales(
  slug: string,
  preferred: string[]
): Promise<{ page: Page; locales: string[] } | null> {
  const tried = new Set<string>();
  let found: Page | null = null;
  for (const locale of preferred.filter(Boolean)) {
    if (tried.has(locale)) continue;
    tried.add(locale);
    found = await getPublicPlatformPage(slug, locale);
    if (found) break;
  }
  if (!found) return null;
  let locales = [found.locale];
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/pages/${found.id}/translations`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.platformPage(slug), revalidateTags.platformPages()] },
    });
    if (res.ok) locales = ((await res.json()) as { locale: string }[]).map((t) => t.locale);
  } catch {
    // the language selector is an extra
  }
  return { page: found, locales };
}

/** Identity and meta tags of the portal (`branding` module). `null` if the module is off or the backend does not answer: the
 * layout uses the default values, never a page error. */
export async function getSiteSeo(locale: string): Promise<SeoSite | null> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/seo/site?locale=${encodeURIComponent(locale)}`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.siteSeo()] },
    });
    return res.ok ? ((await res.json()) as SeoSite) : null;
  } catch {
    return null;
  }
}

/** One page of the global sitemap (`GET /seo/sitemap`). */
export async function getSitemapPage(offset: number, limit: number): Promise<SitemapPage | null> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/seo/sitemap?offset=${offset}&limit=${limit}`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed(), revalidateTags.siteSeo(), revalidateTags.platformPages()] },
    });
    return res.ok ? ((await res.json()) as SitemapPage) : null;
  } catch {
    return null;
  }
}

/** Active personal domains of the Spaces (`GET /domains`, `custom_domains` module): slug → domain. Empty on error
 * and with the module off. Used to write canonical addresses in the portal feeds and sitemaps. */
export async function getSpaceDomains(): Promise<Map<string, string>> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/domains`, {
      next: { revalidate: 60, tags: [revalidateTags.feed()] },
    });
    if (!res.ok) return new Map();
    const rows = (await res.json()) as DomainMapping[];
    return new Map(rows.map((r) => [r.slug, r.domain]));
  } catch {
    return new Map();
  }
}

/** Sitemap of a space; `null` if it does not exist or is not indexable. Without cache: with a time-based cache Next
 * keeps serving the last 200 when the backend switches to 404 (space no longer indexable). */
export async function getSpaceSitemap(slug: string): Promise<SpaceSitemap | null> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${encodeURIComponent(slug)}/sitemap`, {
      cache: "no-store",
    });
    return res.ok ? ((await res.json()) as SpaceSitemap) : null;
  } catch {
    return null;
  }
}

/** Categories of the blog for the filters of its public homepage (mockup 3f). */
export async function getPublicBlogCategories(slug: string): Promise<Category[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/categories`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (!res.ok) return [];
  return (await res.json()) as Category[];
}

/** B9: public publications of the blog (only with published chapters). */
export async function getPublicPublications(slug: string): Promise<Publication[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/publications`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (!res.ok) return [];
  return (await res.json()) as Publication[];
}

/** B9: chapter index of a publication; `null` if it does not exist or has no published chapters. */
export async function getPublicPublication(slug: string, name: string): Promise<PublicationDetail | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/publications/${name}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della pubblicazione.`);
  return (await res.json()) as PublicationDetail;
}
