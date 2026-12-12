import type { Metadata, ResolvingMetadata } from "next";
import { spaceTitleOf, withSiteOpenGraph } from "@/lib/metadata";
import { getLocale, getTranslations } from "next-intl/server";
import Link from "next/link";
import { notFound } from "next/navigation";
import type { ReactNode } from "react";

import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { PublicIndexHeader } from "@/components/blog/PublicIndexHeader";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { PublicEmptyState, PublicFilterDisclosure, PublicFilterGroup, PublicFilterLink, PublicToolbar } from "@/components/blog/PublicIndexParts";
import { ArchivePager, ArchiveSearchForm, archiveActiveFilterCount, archiveControlLabels } from "@/components/blog/ArchiveControls";
import { ARCHIVE_PAGE_SIZE, archiveHref, parseArchiveQuery, type ArchiveParams } from "@/lib/archive";
import { renderNoteInline } from "@/lib/markdown";
import { currentBlogLinks } from "@/lib/blog-links";
import { getBlogBibliographyPage, getPrimaryBlogSlug, getPublicBlog, getPublicBlogConfig, getPublicPublications, isModuleActive } from "@/lib/server-api";
import { spaceHref, spaceCanonical } from "@/lib/site";
import { hasIntegratedWiki } from "@/lib/space-mode";

const FOCUS = "focus-visible:outline-2 focus-visible:outline-primary";

interface PageParams {
  blogSlug: string;
}

export async function generateMetadata({ params }: { params: Promise<PageParams> }, parent: ResolvingMetadata): Promise<Metadata> {
  const { blogSlug } = await params;
  const [blog, t, primary] = await Promise.all([getPublicBlog(blogSlug), getTranslations("BlogNav"), getPrimaryBlogSlug()]);
  if (!blog) return { title: await spaceTitleOf({ page: t("bibliography") }) };
  const title = await spaceTitleOf({ page: t("bibliography"), title: blog.title, subtitle: blog.subtitle });
  const href = spaceHref(blogSlug, "/bibliografia", primary);
  return {
    title,
    alternates: { canonical: spaceCanonical(blog, href) },
    robots: blog.search_indexing_enabled ? undefined : { index: false, follow: false },
    openGraph: await withSiteOpenGraph(parent, { title, type: "website", url: spaceCanonical(blog, href) }),
  };
}

/** /{blog}/bibliografia (mockup 2a/3a): deduplicated notes from published posts,
 * numbered, with the posts that cite them. The filter by type (book/article/web)
 * needs notes as entities with `kind` (block B8). Here only the sorting. */
export default async function BlogBibliographyPage({
  params,
  searchParams,
}: {
  params: Promise<PageParams>;
  searchParams: Promise<ArchiveParams & { sort?: string; kind?: string }>;
}) {
  // the `notes` module is off: the page does not exist
  if (!(await isModuleActive("notes"))) notFound();
  const [{ blogSlug }, sp] = await Promise.all([params, searchParams]);
  const { sort, kind } = sp;
  const query = parseArchiveQuery(sp);
  const [blog, result, config, t, tf, locale, links] = await Promise.all([
    getPublicBlog(blogSlug),
    getBlogBibliographyPage(blogSlug, { q: query.q, year: query.year, month: query.month, page: query.page, page_size: ARCHIVE_PAGE_SIZE, kind, sort }),
    getPublicBlogConfig(blogSlug),
    getTranslations("BibliographyPage"),
    getTranslations("ArchiveControls"),
    getLocale(),
    currentBlogLinks(blogSlug),
  ]);
  if (!blog) notFound();
  // Hidden by the owner in the "Funzionalità" settings: the page does not exist.
  if (!blog.public_bibliography_enabled) notFound();
  const hasPublications = (await getPublicPublications(blogSlug).catch(() => [])).length > 0;
  if (blogIsOffline(blog)) {
    return (
      <BlogPageShell config={config}>
        <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="bibliography" />
        <BlogStateNotice blog={blog} />
      </BlogPageShell>
    );
  }
  if (!result) notFound();
  const tb = await getTranslations("Bibliography");
  const path = `${links.basePath}/bibliografia`;
  // searched, filtered (kind), sorted and paginated by the API (`/bibliography/page`)
  const pageData = { items: result.items, page: result.page, pageCount: result.page_count, offset: result.offset };
  const years = result.years;
  const filterActive = query.q !== "" || query.year !== null || query.month !== null;
  const { form: formLabels, pager } = archiveControlLabels(tf);
  const kinds = (result.kinds ?? []) as ("book" | "article" | "web" | "note")[];
  const kindCounts = result.kind_counts ?? {};
  const allTotal = result.all_total ?? result.total;
  const href = (next: { kind?: string; sort?: string }) => archiveHref(path, sp, { kind: next.kind ?? kind, sort: next.sort ?? sort, page: "" });
  const postCount = result.post_count ?? 0;

  return (
    <BlogPageShell config={config}>
      <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="bibliography" actions={<BlogHeaderActions slug={blogSlug} />} />
      <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <PublicIndexHeader title={t("title")} description={t("subtitle", { notes: allTotal, posts: postCount })} />
        <PublicFilterDisclosure label={formLabels.legend} activeCount={archiveActiveFilterCount(query, (kind ? 1 : 0) + (sort === "cited" ? 1 : 0))} open={filterActive || Boolean(kind) || sort === "cited"}>
          <ArchiveSearchForm
            action={path}
            query={query}
            years={years}
            locale={locale}
            hidden={{ kind, sort }}
            resetHref={archiveHref(path, sp, { q: "", year: "", month: "", page: "" })}
            labels={formLabels}
          />
          <PublicToolbar>
            <PublicFilterGroup label={t("filterLabel")}>
              <PublicFilterLink href={href({ kind: "" })} active={!kind}>
                {t("all", { count: allTotal })}
              </PublicFilterLink>
              {kinds.map((k) => (
                <PublicFilterLink key={k} href={href({ kind: k })} active={kind === k}>
                  {tb(`kind.${k}`)} · {kindCounts[k] ?? 0}
                </PublicFilterLink>
              ))}
            </PublicFilterGroup>
            <PublicFilterGroup label={t("sortLabel")}>
              <PublicFilterLink href={href({ sort: "" })} active={sort !== "cited"}>
                {t("sortFirst")}
              </PublicFilterLink>
              <PublicFilterLink href={href({ sort: "cited" })} active={sort === "cited"}>
                {t("sortCited")}
              </PublicFilterLink>
            </PublicFilterGroup>
          </PublicToolbar>
        </PublicFilterDisclosure>
        {result.total === 0 ? (
          <PublicEmptyState>{filterActive ? tf("emptyFiltered") : t("empty")}</PublicEmptyState>
        ) : (
          <>
          <ol className="mt-6 flex flex-col gap-3 md:gap-4">
            {pageData.items.map((entry, j) => {
              const i = pageData.offset + j;
              const details = (
                [
                  entry.source,
                  entry.issued,
                  entry.page ? tb("page", { page: entry.page }) : null,
                  entry.isbn ? tb("isbn", { isbn: entry.isbn }) : null,
                  entry.doi ? (
                    <a
                      key="doi"
                      href={`https://doi.org/${entry.doi}`}
                      target="_blank"
                      rel="noopener noreferrer nofollow"
                      className={`inline-flex min-h-11 items-center break-all text-primary no-underline hover:underline ${FOCUS}`}
                    >
                      doi.org/{entry.doi}
                    </a>
                  ) : null,
                ] as (ReactNode | null)[]
              )
                .filter((part): part is ReactNode => part !== null && part !== "")
                .reduce<ReactNode[]>((acc, part, n) => (n > 0 ? [...acc, " · ", part] : [part]), []);
              return (
                <li
                  key={i}
                  className="grid grid-cols-[minmax(0,1fr)] gap-2 rounded-[10px] border border-border bg-surface p-4 md:grid-cols-[44px_minmax(0,1fr)] md:gap-4 md:p-6"
                >
                  <span className="font-serif text-[15px] text-muted md:pt-0.5 md:text-[19px]">{String(i + 1).padStart(2, "0")}</span>
                  <div className="flex min-w-0 flex-col gap-3">
                    {(entry.title || entry.author || details.length > 0) && (
                      <div className="flex flex-col gap-1">
                        {entry.title && <h2 className="break-words font-serif text-[19px] leading-snug md:text-[22px]">{entry.title}</h2>}
                        {entry.author && <p className="break-words text-[15px] font-medium">{entry.author}</p>}
                        {details.length > 0 && <p className="break-words text-[13px] text-muted">{details}</p>}
                      </div>
                    )}
                    <div
                      className="notturni-prose max-w-[75ch] break-words text-[15px] leading-[1.55] md:text-base"
                      dangerouslySetInnerHTML={{ __html: renderNoteInline(entry.content) }}
                    />
                    {entry.url && (
                      <a
                        href={entry.url}
                        target="_blank"
                        rel="noopener noreferrer nofollow"
                        className={`flex min-h-11 min-w-0 items-center break-all text-[13px] text-primary no-underline hover:underline ${FOCUS}`}
                      >
                        {entry.url.replace(/^https?:\/\//, "")}
                      </a>
                    )}
                    <div className="flex flex-col gap-1 border-t border-border pt-3 text-[13px] text-muted">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <span className="font-semibold uppercase tracking-[.06em]">{tb("citedIn")}</span>
                        <span className="flex flex-wrap items-center gap-2">
                          {entry.kind && (
                            <span className="rounded border border-border px-1.5 py-0.5 font-mono text-[11px] uppercase tracking-[.06em]">{tb(`kind.${entry.kind}`)}</span>
                          )}
                          <span className="font-semibold text-foreground">{tb("citations", { count: entry.citations.length })}</span>
                        </span>
                      </div>
                      <ul className="flex flex-col md:flex-row md:flex-wrap md:gap-x-5">
                        {entry.citations.map((c) => (
                          <li key={`${c.permalink}-${c.idx}`} className="min-w-0">
                            <Link
                              href={`${links.fromPermalink(c.permalink)}#fn-${c.idx}`}
                              className={`inline-flex min-h-11 items-center break-words text-primary no-underline hover:underline ${FOCUS}`}
                            >
                              {c.post_title}
                              {c.locale !== blog.default_locale ? ` (${c.locale})` : ""}
                            </Link>
                          </li>
                        ))}
                      </ul>
                    </div>
                  </div>
                </li>
              );
            })}
          </ol>
          <ArchivePager
            page={pageData.page}
            pageCount={pageData.pageCount}
            prevHref={archiveHref(path, sp, { page: pageData.page - 1 })}
            nextHref={archiveHref(path, sp, { page: pageData.page + 1 })}
            labels={pager(pageData.page, pageData.pageCount)}
          />
          </>
        )}
      </main>
    </BlogPageShell>
  );
}
