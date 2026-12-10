import type { Metadata, ResolvingMetadata } from "next";
import { spaceTitleOf, withSiteOpenGraph } from "@/lib/metadata";
import { getLocale, getTranslations } from "next-intl/server";
import Link from "next/link";
import { notFound } from "next/navigation";

import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { ExpandIcon } from "@/components/editor/icons";
import { LightboxMetadata } from "@/components/Lightbox";
import { PublicIndexHeader } from "@/components/blog/PublicIndexHeader";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { PublicEmptyState, PublicFilterDisclosure, PublicFilterGroup, PublicFilterLink, PublicToolbar } from "@/components/blog/PublicIndexParts";
import { ArchivePager, ArchiveSearchForm, archiveActiveFilterCount, archiveControlLabels } from "@/components/blog/ArchiveControls";
import { isMediaSensitive, type SensitivityCategory } from "@/lib/content-media";
import { currentBlogLinks } from "@/lib/blog-links";
import { ARCHIVE_IMAGE_PAGE_SIZE, archiveHref, filterArchive, listArchiveYears, paginateArchive, parseArchiveQuery, type ArchiveParams } from "@/lib/archive";
import { formatDate } from "@/lib/format";
import { getBlogMediaBibliography, getPrimaryBlogSlug, getPublicBlog, getPublicBlogConfig, getPublicPublications } from "@/lib/server-api";
import { spaceHref } from "@/lib/site";
import type { MediaBibliographyEntry } from "@/lib/types";
import { hasIntegratedWiki } from "@/lib/space-mode";

interface PageParams {
  blogSlug: string;
}

export async function generateMetadata({ params }: { params: Promise<PageParams> }, parent: ResolvingMetadata): Promise<Metadata> {
  const { blogSlug } = await params;
  const [blog, t, primary] = await Promise.all([getPublicBlog(blogSlug), getTranslations("BlogNav"), getPrimaryBlogSlug()]);
  if (!blog) return { title: await spaceTitleOf({ page: t("media") }) };
  const title = await spaceTitleOf({ page: t("media"), title: blog.title, subtitle: blog.subtitle });
  const href = spaceHref(blogSlug, "/media", primary);
  return {
    title,
    alternates: { canonical: href },
    robots: blog.search_indexing_enabled ? undefined : { index: false, follow: false },
    openGraph: await withSiteOpenGraph(parent, { title, type: "website", url: href }),
  };
}

function MediaFigure({
  entry,
  locale,
  defaultLocale,
  resolvePermalink,
  expandLabel,
  revealLabel,
  sensitivityLabels,
  tagHref,
}: {
  entry: MediaBibliographyEntry;
  locale: string;
  defaultLocale: string;
  resolvePermalink: (permalink: string) => string;
  expandLabel: string;
  revealLabel: string;
  sensitivityLabels: Record<SensitivityCategory, string>;
  /** URL that searches for a tag. */
  tagHref: (tag: string) => string;
}) {
  // Own tags first, then the tags inherited from the visible posts; no duplicates.
  const tags = [...new Set([...entry.tags, ...entry.inherited_tags])];
  // Same condition as the media library in the dashboard: flagged
  // by automoderation (`is_sensitive`) or by the author (categories).
  // With the `image_moderation` module off, only the categories flag it.
  const sensitive = isMediaSensitive(entry);
  const first = entry.citations[0];
  // Shown on every card, also when the footer link is not rendered.
  const usedAt = first?.used_at ?? entry.citations.find((c) => c.used_at)?.used_at ?? null;
  // The library title leads; the alt text replaces a missing title.
  const heading = entry.title || entry.alt_text;
  return (
    <figure className="flex min-w-0 flex-col gap-2">
      {sensitive ? (
        // <label> for the native label→checkbox association (see the post page).
        <label className="sensitive-image-wrapper relative block aspect-[4/3] overflow-hidden rounded-[10px] border border-border bg-surface focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-primary">
          <input type="checkbox" className="sensitive-image-toggle" aria-label={revealLabel} />
          {/* eslint-disable-next-line @next/next/no-img-element -- external storage URL */}
          <img src={entry.url} alt={entry.alt_text} className="h-full w-full object-cover" />
          <span className="sensitive-image-overlay">{sensitivityLabels[entry.categories[0] ?? "other"]}</span>
          <button type="button" className="lightbox-expand-btn" data-lightbox-src={entry.url} data-lightbox-alt={entry.alt_text} aria-label={expandLabel}>
            <ExpandIcon />
          </button>
        </label>
      ) : (
        <span className="relative block aspect-[4/3] overflow-hidden rounded-[10px] border border-border bg-surface">
          {/* eslint-disable-next-line @next/next/no-img-element -- external storage URL */}
          <img
            src={entry.url}
            alt={entry.alt_text}
            data-lightbox="1"
            tabIndex={0}
            role="button"
            // `alt_text` can be empty. Without a fallback, the keyboard control
            // would have no accessible name (bug reported by the Copilot review).
            aria-label={entry.alt_text || expandLabel}
            className="h-full w-full cursor-zoom-in rounded-[10px] object-cover focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary"
          />
        </span>
      )}
      <figcaption className="flex min-w-0 flex-1 flex-col gap-1 text-[13px] leading-snug">
        {heading && <span className="line-clamp-2 break-words font-serif text-[17px] text-foreground">{heading}</span>}
        {tags.length > 0 && (
          <span className="flex flex-wrap gap-x-1 text-[13px]">
            {tags.map((tag) => (
              <Link key={tag} href={tagHref(tag)} className={`inline-flex min-h-11 items-center break-all text-primary no-underline hover:underline ${FOCUS_RING}`}>
                #{tag}
              </Link>
            ))}
          </span>
        )}
        {entry.caption && <span className="line-clamp-3 whitespace-pre-line break-words text-muted">{entry.caption}</span>}
        {usedAt && <time dateTime={usedAt} className="text-muted">{formatDate(usedAt, locale, { day: "numeric", month: "short", year: "numeric" })}</time>}
        {first && (
          <span className="mt-auto flex min-w-0 flex-wrap items-center gap-x-1.5 border-t border-border text-muted">
            <Link
              href={resolvePermalink(first.permalink)}
              className="inline-flex min-h-11 min-w-0 items-center break-words text-primary no-underline hover:underline focus-visible:outline-2 focus-visible:outline-primary"
            >
              {first.post_title}
              {first.locale !== defaultLocale ? ` (${first.locale})` : ""}
            </Link>
            {entry.citations.length > 1 && <span>+{entry.citations.length - 1}</span>}
          </span>
        )}
      </figcaption>
    </figure>
  );
}

const FOCUS_RING = "focus-visible:outline-2 focus-visible:outline-primary";

/** /{blog}/media (mockup 2b/3a): grid of the images cited in published posts.
 * The "per post" view groups them by the first post that uses them. */
export default async function BlogMediaBibliographyPage({
  params,
  searchParams,
}: {
  params: Promise<PageParams>;
  searchParams: Promise<ArchiveParams & { view?: string }>;
}) {
  const [{ blogSlug }, sp] = await Promise.all([params, searchParams]);
  const { view } = sp;
  const query = parseArchiveQuery(sp);
  const [blog, allEntries, config, t, tf, locale, links] = await Promise.all([
    getPublicBlog(blogSlug),
    getBlogMediaBibliography(blogSlug),
    getPublicBlogConfig(blogSlug),
    getTranslations("MediaPage"),
    getTranslations("ArchiveControls"),
    getLocale(),
    currentBlogLinks(blogSlug),
  ]);
  if (!blog) notFound();
  // Hidden by the owner in the "Funzionalità" settings: the page does not exist.
  if (!blog.public_media_enabled) notFound();
  const hasPublications = (await getPublicPublications(blogSlug).catch(() => [])).length > 0;
  if (blogIsOffline(blog)) {
    return (
      <BlogPageShell config={config}>
        <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="media" />
        <BlogStateNotice blog={blog} />
      </BlogPageShell>
    );
  }
  if (!allEntries) notFound();
  const basePath = `${links.basePath}/media`;
  const entries = filterArchive(
    allEntries,
    {
      text: (e) => [e.title, e.alt_text, e.caption, ...e.tags, ...e.inherited_tags, ...e.citations.map((c) => c.post_title)],
      dates: (e) => e.citations.map((c) => c.used_at),
    },
    query,
  );
  const pageData = paginateArchive(entries, query.page, ARCHIVE_IMAGE_PAGE_SIZE);
  const years = listArchiveYears(allEntries, (e) => e.citations.map((c) => c.used_at));
  const filterActive = query.q !== "" || query.year !== null || query.month !== null;
  const { form: formLabels, pager } = archiveControlLabels(tf);
  const tagHref = (tag: string) => archiveHref(basePath, sp, { q: tag, page: "" });
  const tSensitivity = await getTranslations("SensitivityCategories");
  const sensitivityLabels: Record<SensitivityCategory, string> = {
    suggestive: tSensitivity("suggestive"),
    nudity: tSensitivity("nudity"),
    explicit: tSensitivity("explicit"),
    other: tSensitivity("other"),
  };
  const figureProps = { locale, defaultLocale: blog.default_locale, resolvePermalink: links.fromPermalink, expandLabel: t("expandImage"), revealLabel: t("revealImage"), sensitivityLabels, tagHref };

  const byPost = new Map<string, { title: string; items: MediaBibliographyEntry[] }>();
  for (const entry of pageData.items) {
    const first = entry.citations[0];
    const key = first?.permalink ?? "";
    const group = byPost.get(key) ?? { title: first?.post_title ?? "", items: [] };
    group.items.push(entry);
    byPost.set(key, group);
  }

  const metadata = Object.fromEntries(
    allEntries.map((e) => [e.url, { title: e.title ?? "", caption: e.caption ?? null, alt_text: e.alt_text }]),
  );

  return (
    <BlogPageShell config={config}>
      <LightboxMetadata items={metadata} />
      <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="media" actions={<BlogHeaderActions slug={blogSlug} />} />
      <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <PublicIndexHeader title={t("title")} description={t("subtitle", { count: entries.length })} />
        <PublicFilterDisclosure label={formLabels.legend} activeCount={archiveActiveFilterCount(query)} open={filterActive}>
          <ArchiveSearchForm
            action={basePath}
            query={query}
            years={years}
            locale={locale}
            hidden={{ view }}
            resetHref={archiveHref(basePath, sp, { q: "", year: "", month: "", page: "" })}
            labels={formLabels}
          />
        </PublicFilterDisclosure>
        <PublicToolbar>
          <PublicFilterGroup label={t("viewLabel")}>
            <PublicFilterLink href={archiveHref(basePath, sp, { view: "", page: "" })} active={view !== "post"}>
              {t("grid")}
            </PublicFilterLink>
            <PublicFilterLink href={archiveHref(basePath, sp, { view: "post", page: "" })} active={view === "post"}>
              {t("byPost")}
            </PublicFilterLink>
          </PublicFilterGroup>
        </PublicToolbar>
        {entries.length === 0 ? (
          <PublicEmptyState>{filterActive ? tf("emptyFiltered") : t("empty")}</PublicEmptyState>
        ) : view === "post" ? (
          <div className="mt-6 flex flex-col gap-8">
            {[...byPost.entries()].map(([permalink, group]) => (
              <section key={permalink} className="flex flex-col gap-3">
                <h2 className="border-b border-border font-serif text-[19px] md:text-[22px]">
                  <Link
                    href={links.fromPermalink(permalink)}
                    className="inline-flex min-h-11 items-center break-words text-foreground no-underline hover:text-primary focus-visible:outline-2 focus-visible:outline-primary"
                  >
                    {group.title}
                  </Link>
                </h2>
                <div className="grid grid-cols-1 gap-x-5 gap-y-8 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                  {group.items.map((entry, i) => (
                    <MediaFigure key={i} entry={entry} {...figureProps} />
                  ))}
                </div>
              </section>
            ))}
          </div>
        ) : (
          <div className="mt-6 grid grid-cols-1 gap-x-5 gap-y-8 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {pageData.items.map((entry, i) => (
              <MediaFigure key={i} entry={entry} {...figureProps} />
            ))}
          </div>
        )}
        {entries.length > 0 && (
          <ArchivePager
            page={pageData.page}
            pageCount={pageData.pageCount}
            prevHref={archiveHref(basePath, sp, { page: pageData.page - 1 })}
            nextHref={archiveHref(basePath, sp, { page: pageData.page + 1 })}
            labels={pager(pageData.page, pageData.pageCount)}
          />
        )}
      </main>
    </BlogPageShell>
  );
}
