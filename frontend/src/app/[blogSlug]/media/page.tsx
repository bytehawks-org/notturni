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
import { PublicEmptyState, PublicFilterGroup, PublicFilterLink, PublicToolbar } from "@/components/blog/PublicIndexParts";
import { SENSITIVITY_CATEGORY_LABELS, isMediaSensitive } from "@/lib/content-media";
import { currentBlogLinks } from "@/lib/blog-links";
import { formatDate } from "@/lib/format";
import { getBlogMediaBibliography, getPrimaryBlogSlug, getPublicBlog, getPublicBlogConfig, getPublicPublications } from "@/lib/server-api";
import { spaceHref } from "@/lib/site";
import type { MediaBibliographyEntry } from "@/lib/types";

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
}: {
  entry: MediaBibliographyEntry;
  locale: string;
  defaultLocale: string;
  resolvePermalink: (permalink: string) => string;
  expandLabel: string;
  revealLabel: string;
}) {
  // Stessa condizione della libreria media del dashboard: segnalata
  // dall'automoderazione (`is_sensitive`) oppure dall'autore (categorie).
  // Con il modulo `image_moderation` spento solo le categorie la segnalano.
  const sensitive = isMediaSensitive(entry);
  const first = entry.citations[0];
  // The library title leads; the alt text replaces a missing title.
  const heading = entry.title || entry.alt_text;
  return (
    <figure className="flex min-w-0 flex-col gap-2">
      {sensitive ? (
        // <label> per l'associazione nativa label→checkbox (vedi pagina del post).
        <label className="sensitive-image-wrapper relative block aspect-[4/3] overflow-hidden rounded-[10px] border border-border bg-surface focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-primary">
          <input type="checkbox" className="sensitive-image-toggle" aria-label={revealLabel} />
          {/* eslint-disable-next-line @next/next/no-img-element -- URL storage esterno */}
          <img src={entry.url} alt={entry.alt_text} className="h-full w-full object-cover" />
          <span className="sensitive-image-overlay">{SENSITIVITY_CATEGORY_LABELS[entry.categories[0] ?? "other"]}</span>
          <button type="button" className="lightbox-expand-btn" data-lightbox-src={entry.url} data-lightbox-alt={entry.alt_text} aria-label={expandLabel}>
            <ExpandIcon />
          </button>
        </label>
      ) : (
        <span className="relative block aspect-[4/3] overflow-hidden rounded-[10px] border border-border bg-surface">
          {/* eslint-disable-next-line @next/next/no-img-element -- URL storage esterno */}
          <img
            src={entry.url}
            alt={entry.alt_text}
            data-lightbox="1"
            tabIndex={0}
            role="button"
            // `alt_text` può essere vuoto: senza un fallback il controllo da
            // tastiera resterebbe senza nome accessibile (bug segnalato
            // dalla review Copilot).
            aria-label={entry.alt_text || expandLabel}
            className="h-full w-full cursor-zoom-in rounded-[10px] object-cover focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary"
          />
        </span>
      )}
      <figcaption className="flex min-w-0 flex-1 flex-col gap-1 text-[13px] leading-snug">
        {heading && <span className="line-clamp-2 break-words font-serif text-[17px] text-foreground">{heading}</span>}
        {entry.caption && <span className="line-clamp-3 whitespace-pre-line break-words text-muted">{entry.caption}</span>}
        {first && (
          <span className="mt-auto flex min-w-0 flex-wrap items-center gap-x-1.5 border-t border-border text-muted">
            <Link
              href={resolvePermalink(first.permalink)}
              className="inline-flex min-h-11 min-w-0 items-center break-words text-primary no-underline hover:underline focus-visible:outline-2 focus-visible:outline-primary"
            >
              {first.post_title}
              {first.locale !== defaultLocale ? ` (${first.locale})` : ""}
            </Link>
            {first.used_at && <span>· {formatDate(first.used_at, locale, { day: "numeric", month: "short", year: "numeric" })}</span>}
            {entry.citations.length > 1 && <span>+{entry.citations.length - 1}</span>}
          </span>
        )}
      </figcaption>
    </figure>
  );
}

/** /{blog}/media (mockup 2b/3a): griglia delle immagini citate nei post
 * pubblicati; vista "per post" raggruppa per primo post che le usa. */
export default async function BlogMediaBibliographyPage({
  params,
  searchParams,
}: {
  params: Promise<PageParams>;
  searchParams: Promise<{ view?: string }>;
}) {
  const [{ blogSlug }, { view }] = await Promise.all([params, searchParams]);
  const [blog, entries, config, t, locale, links] = await Promise.all([
    getPublicBlog(blogSlug),
    getBlogMediaBibliography(blogSlug),
    getPublicBlogConfig(blogSlug),
    getTranslations("MediaPage"),
    getLocale(),
    currentBlogLinks(blogSlug),
  ]);
  if (!blog) notFound();
  const hasPublications = (await getPublicPublications(blogSlug).catch(() => [])).length > 0;
  if (blogIsOffline(blog)) {
    return (
      <BlogPageShell config={config}>
        <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasPublications={hasPublications} current="media" />
        <BlogStateNotice blog={blog} />
      </BlogPageShell>
    );
  }
  if (!entries) notFound();

  const byPost = new Map<string, { title: string; items: MediaBibliographyEntry[] }>();
  for (const entry of entries) {
    const first = entry.citations[0];
    const key = first?.permalink ?? "";
    const group = byPost.get(key) ?? { title: first?.post_title ?? "", items: [] };
    group.items.push(entry);
    byPost.set(key, group);
  }

  const metadata = Object.fromEntries(
    entries.map((e) => [e.url, { title: e.title ?? "", caption: e.caption ?? null, alt_text: e.alt_text }]),
  );

  return (
    <BlogPageShell config={config}>
      <LightboxMetadata items={metadata} />
      <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasPublications={hasPublications} current="media" actions={<BlogHeaderActions slug={blogSlug} />} />
      <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <PublicIndexHeader title={t("title")} description={t("subtitle", { count: entries.length })} />
        <PublicToolbar>
          <PublicFilterGroup label={t("viewLabel")}>
            <PublicFilterLink href={`${links.basePath}/media`} active={view !== "post"}>
              {t("grid")}
            </PublicFilterLink>
            <PublicFilterLink href={`${links.basePath}/media?view=post`} active={view === "post"}>
              {t("byPost")}
            </PublicFilterLink>
          </PublicFilterGroup>
        </PublicToolbar>
        {entries.length === 0 ? (
          <PublicEmptyState>{t("empty")}</PublicEmptyState>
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
                    <MediaFigure key={i} entry={entry} locale={locale} defaultLocale={blog.default_locale} resolvePermalink={links.fromPermalink} expandLabel={t("expandImage")} revealLabel={t("revealImage")} />
                  ))}
                </div>
              </section>
            ))}
          </div>
        ) : (
          <div className="mt-6 grid grid-cols-1 gap-x-5 gap-y-8 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {entries.map((entry, i) => (
              <MediaFigure key={i} entry={entry} locale={locale} defaultLocale={blog.default_locale} resolvePermalink={links.fromPermalink} expandLabel={t("expandImage")} revealLabel={t("revealImage")} />
            ))}
          </div>
        )}
      </main>
    </BlogPageShell>
  );
}
