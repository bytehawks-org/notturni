import type { Metadata, ResolvingMetadata } from "next";
import { spaceTitleOf, withSiteOpenGraph } from "@/lib/metadata";
import { getLocale, getTranslations } from "next-intl/server";
import Link from "next/link";
import { notFound } from "next/navigation";

import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { PublicIndexHeader } from "@/components/blog/PublicIndexHeader";
import { PublicEmptyState, PublicFilterDisclosure } from "@/components/blog/PublicIndexParts";
import { ArchivePager, ArchiveSearchForm, archiveActiveFilterCount, archiveControlLabels } from "@/components/blog/ArchiveControls";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { currentBlogLinks } from "@/lib/blog-links";
import { ARCHIVE_PAGE_SIZE, archiveHref, filterArchive, listArchiveYears, paginateArchive, parseArchiveQuery, type ArchiveParams } from "@/lib/archive";
import { formatDate } from "@/lib/format";
import { getBlogLinksBibliography, getPrimaryBlogSlug, getPublicBlog, getPublicBlogConfig, getPublicPublications } from "@/lib/server-api";
import { spaceHref } from "@/lib/site";
import type { LinkBibliographyEntry } from "@/lib/types";
import { hasIntegratedWiki } from "@/lib/space-mode";

const FOCUS = "focus-visible:outline-2 focus-visible:outline-primary";

interface PageParams {
  blogSlug: string;
}

export async function generateMetadata({ params }: { params: Promise<PageParams> }, parent: ResolvingMetadata): Promise<Metadata> {
  const { blogSlug } = await params;
  const [blog, t, primary] = await Promise.all([getPublicBlog(blogSlug), getTranslations("BlogNav"), getPrimaryBlogSlug()]);
  if (!blog) return { title: await spaceTitleOf({ page: t("links") }) };
  const title = await spaceTitleOf({ page: t("links"), title: blog.title, subtitle: blog.subtitle });
  const href = spaceHref(blogSlug, "/link", primary);
  return {
    title,
    alternates: { canonical: href },
    robots: blog.search_indexing_enabled ? undefined : { index: false, follow: false },
    openGraph: await withSiteOpenGraph(parent, { title, type: "website", url: href }),
  };
}

function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

/** /{blog}/link (mockup 2c/3a): all URLs cited in published posts,
 * grouped by site and sorted by number of links. */
export default async function BlogLinksBibliographyPage({ params, searchParams }: { params: Promise<PageParams>; searchParams: Promise<ArchiveParams> }) {
  const [{ blogSlug }, sp] = await Promise.all([params, searchParams]);
  const query = parseArchiveQuery(sp);
  const [blog, allEntries, config, t, tl, tb, tf, locale, links] = await Promise.all([
    getPublicBlog(blogSlug),
    getBlogLinksBibliography(blogSlug),
    getPublicBlogConfig(blogSlug),
    getTranslations("LinksPage"),
    getTranslations("Links"),
    getTranslations("Bibliography"),
    getTranslations("ArchiveControls"),
    getLocale(),
    currentBlogLinks(blogSlug),
  ]);
  if (!blog) notFound();
  // Hidden by the owner in the "Funzionalità" settings: the page does not exist.
  if (!blog.public_links_enabled) notFound();
  const hasPublications = (await getPublicPublications(blogSlug).catch(() => [])).length > 0;
  if (blogIsOffline(blog)) {
    return (
      <BlogPageShell config={config}>
        <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="links" />
        <BlogStateNotice blog={blog} />
      </BlogPageShell>
    );
  }
  if (!allEntries) notFound();
  const entries = filterArchive(
    allEntries,
    {
      text: (e) => [e.url, e.link_text, ...e.citations.map((c) => c.post_title)],
      dates: (e) => e.citations.map((c) => c.used_at),
    },
    query,
  );
  const years = listArchiveYears(allEntries, (e) => e.citations.map((c) => c.used_at));
  const filterActive = query.q !== "" || query.year !== null || query.month !== null;
  const { form: formLabels, pager } = archiveControlLabels(tf);
  const basePath = `${links.basePath}/link`;

  // Groups are built on the whole filtered list (for the header stats), then the
  // entries are paginated in group order and regrouped for the page.
  const groups = new Map<string, LinkBibliographyEntry[]>();
  for (const entry of entries) {
    const host = hostOf(entry.url);
    groups.set(host, [...(groups.get(host) ?? []), entry]);
  }
  const orderedGroups = [...groups.entries()].sort((a, b) => b[1].length - a[1].length);
  const pageData = paginateArchive(
    orderedGroups.flatMap(([, items]) => items),
    query.page,
    ARCHIVE_PAGE_SIZE,
  );
  const pageGroupMap = new Map<string, LinkBibliographyEntry[]>();
  for (const entry of pageData.items) {
    const host = hostOf(entry.url);
    pageGroupMap.set(host, [...(pageGroupMap.get(host) ?? []), entry]);
  }
  const sortedGroups = [...pageGroupMap.entries()].map(([host, items], i) => ({
    host,
    items,
    id: `site-${i + 1}`,
    citationCount: items.reduce((sum, item) => sum + item.citations.length, 0),
    postCount: new Set(items.flatMap((item) => item.citations.map((c) => c.permalink))).size,
  }));

  return (
    <BlogPageShell config={config}>
      <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="links" actions={<BlogHeaderActions slug={blogSlug} />} />
      <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <PublicIndexHeader
          title={t("title")}
          description={t("subtitle")}
          stats={entries.length > 0 && `${tl("count", { count: entries.length })} · ${tl("domains", { count: orderedGroups.length })}`}
        />
        <PublicFilterDisclosure label={formLabels.legend} activeCount={archiveActiveFilterCount(query)} open={filterActive}>
          <ArchiveSearchForm
            action={basePath}
            query={query}
            years={years}
            locale={locale}
            hidden={{}}
            resetHref={archiveHref(basePath, sp, { q: "", year: "", month: "", page: "" })}
            labels={formLabels}
          />
        </PublicFilterDisclosure>
        {entries.length === 0 ? (
          <PublicEmptyState>{filterActive ? tf("emptyFiltered") : t("empty")}</PublicEmptyState>
        ) : (
          <div className="mt-6 flex flex-col gap-6 border-t border-border pt-6 lg:grid lg:grid-cols-[240px_minmax(0,1fr)] lg:items-start lg:gap-10">
            <nav aria-label={tl("domainIndex")} className="min-w-0 lg:sticky lg:top-6 lg:max-h-[calc(100vh-3rem)] lg:overflow-y-auto lg:p-1">
              <ul className="flex flex-wrap gap-2 lg:flex-col lg:gap-0">
                {sortedGroups.map((group) => (
                  <li key={group.id} className="min-w-0 max-w-full">
                    <a
                      href={`#${group.id}`}
                      className={`flex min-h-11 items-center justify-between gap-3 rounded-full border border-border px-3.5 text-[13px] text-muted no-underline hover:text-primary lg:rounded-md lg:border-0 lg:px-2 ${FOCUS}`}
                    >
                      <span className="min-w-0 break-all">{group.host}</span>
                      <span className="font-semibold tabular-nums">{group.items.length}</span>
                    </a>
                  </li>
                ))}
              </ul>
            </nav>
            <div className="flex min-w-0 flex-col gap-4 md:gap-6">
              {sortedGroups.map(({ host, items, id, citationCount, postCount }) => (
                <section key={id} id={id} className="scroll-mt-4 rounded-[10px] border border-border bg-surface">
                  <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 border-b border-border px-4 py-3 md:px-5">
                    <h2 className="min-w-0 break-all font-serif text-[19px] md:text-[22px]">{host}</h2>
                    <span className="text-xs text-muted md:text-[13px]">
                      {tl("count", { count: items.length })} · {tb("citations", { count: citationCount })}
                      {postCount > 1 && ` · ${tl("posts", { count: postCount })}`}
                    </span>
                  </div>
                  <ul className="flex flex-col divide-y divide-border">
                    {items.map((entry) => (
                      <li key={entry.url} className="flex min-w-0 flex-col gap-1 px-4 py-2 md:grid md:grid-cols-[minmax(0,1fr)_220px] md:gap-5 md:px-5 md:py-3">
                        <div className="flex min-w-0 flex-col">
                          <a
                            href={entry.url}
                            target="_blank"
                            rel="noopener noreferrer nofollow"
                            className={`flex min-h-11 items-center break-all text-[15px] font-medium text-foreground no-underline hover:text-primary md:text-base ${FOCUS}`}
                          >
                            {entry.link_text || entry.url}
                          </a>
                          <span className="hidden break-all font-mono text-xs text-muted md:block">{entry.url}</span>
                        </div>
                        {entry.citations.length > 0 && (
                          <div className="flex min-w-0 flex-col text-xs text-muted md:items-end md:text-right md:text-[13px]">
                            <span className="font-semibold">{tb("citations", { count: entry.citations.length })}</span>
                            <ul className="flex flex-col md:items-end">
                              {entry.citations.map((c, j) => (
                                <li key={`${c.permalink}-${j}`} className="min-w-0">
                                  <Link
                                    href={links.fromPermalink(c.permalink)}
                                    className={`flex min-h-11 items-center break-words no-underline hover:underline md:justify-end ${FOCUS}`}
                                  >
                                    <span>
                                      {tl("in")} <span className="text-primary">{c.post_title}</span>
                                      {c.used_at && ` · ${formatDate(c.used_at, locale, { day: "numeric", month: "short", year: "numeric" })}`}
                                    </span>
                                  </Link>
                                </li>
                              ))}
                            </ul>
                          </div>
                        )}
                      </li>
                    ))}
                  </ul>
                </section>
              ))}
            </div>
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
