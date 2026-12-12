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
import { excerpt } from "@/lib/markdown";
import { getPrimaryBlogSlug, getPublicBlog, getPublicBlogConfig, getPublicBlogPosts, getPublicPublications } from "@/lib/server-api";
import { spaceHref, spaceCanonical } from "@/lib/site";
import type { Post } from "@/lib/types";
import { articlesOf, hasIntegratedWiki } from "@/lib/space-mode";

const FOCUS = "focus-visible:outline-2 focus-visible:outline-primary";
/** Characters of the content searched by the text filter (the excerpt is cut before matching). */
const SEARCH_EXCERPT_LENGTH = 2000;

interface PageParams {
  blogSlug: string;
}

export async function generateMetadata({ params }: { params: Promise<PageParams> }, parent: ResolvingMetadata): Promise<Metadata> {
  const { blogSlug } = await params;
  const [blog, t, primary] = await Promise.all([getPublicBlog(blogSlug), getTranslations("ArchivePage"), getPrimaryBlogSlug()]);
  if (!blog) return { title: await spaceTitleOf({ page: t("title") }) };
  const title = await spaceTitleOf({ page: t("title"), title: blog.title, subtitle: blog.subtitle });
  const href = spaceHref(blogSlug, "/archivio", primary);
  return {
    title,
    alternates: { canonical: spaceCanonical(blog, href) },
    robots: blog.search_indexing_enabled ? undefined : { index: false, follow: false },
    openGraph: await withSiteOpenGraph(parent, { title, type: "website", url: spaceCanonical(blog, href) }),
  };
}

/** Publication date used by the filters and the list, or null for an invalid value. */
const publishedAt = (post: Post): string | null => (post.published_at && !Number.isNaN(Date.parse(post.published_at)) ? post.published_at : null);

/** /{blog}/archivio: every published post of the space, newest first, with text search,
 * year and month filters and pagination (same mechanics as the link page). */
export default async function BlogArchivePage({ params, searchParams }: { params: Promise<PageParams>; searchParams: Promise<ArchiveParams> }) {
  const [{ blogSlug }, sp] = await Promise.all([params, searchParams]);
  const query = parseArchiveQuery(sp);
  const [blog, allPosts, config, t, tf, locale, links] = await Promise.all([
    getPublicBlog(blogSlug),
    getPublicBlogPosts(blogSlug, { gate: true }),
    getPublicBlogConfig(blogSlug),
    getTranslations("ArchivePage"),
    getTranslations("ArchiveControls"),
    getLocale(),
    currentBlogLinks(blogSlug),
  ]);
  if (!blog) notFound();
  const hasPublications = (await getPublicPublications(blogSlug).catch(() => [])).length > 0;
  const headerProps = {
    blogSlug,
    basePath: links.basePath,
    homeHref: links.homeHref,
    name: blog.title,
    hasMap: blog.public_map_enabled,
    hasWiki: hasIntegratedWiki(blog),
    hasBibliography: blog.public_bibliography_enabled,
    hasMedia: blog.public_media_enabled,
    hasLinks: blog.public_links_enabled,
    hasPublications,
    current: "posts" as const,
  };
  if (blogIsOffline(blog)) {
    return (
      <BlogPageShell config={config}>
        <BlogHeader {...headerProps} />
        <BlogStateNotice blog={blog} />
      </BlogPageShell>
    );
  }
  if (!allPosts) notFound();

  const dated = articlesOf(blog, allPosts).filter((post) => publishedAt(post) !== null);
  // Newest first; the sort is stable, so posts with the same date keep the API order.
  const sorted = [...dated].sort((a, b) => Date.parse(publishedAt(b) as string) - Date.parse(publishedAt(a) as string));
  const posts = filterArchive(
    sorted,
    {
      text: (post) => [post.title, post.subtitle, ...post.tags, excerpt(post.content, SEARCH_EXCERPT_LENGTH)],
      dates: (post) => [publishedAt(post)],
    },
    query,
  );
  const years = listArchiveYears(sorted, (post) => [publishedAt(post)]);
  const filterActive = query.q !== "" || query.year !== null || query.month !== null;
  const { form: formLabels, pager } = archiveControlLabels(tf);
  const basePath = `${links.basePath}/archivio`;
  const pageData = paginateArchive(posts, query.page, ARCHIVE_PAGE_SIZE);

  return (
    <BlogPageShell config={config}>
      <BlogHeader {...headerProps} actions={<BlogHeaderActions slug={blogSlug} />} />
      <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <PublicIndexHeader
          title={t("title")}
          description={t("subtitle")}
          stats={posts.length > 0 && t("count", { count: posts.length })}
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
        {posts.length === 0 ? (
          <PublicEmptyState>{filterActive ? tf("emptyFiltered") : t("empty")}</PublicEmptyState>
        ) : (
          <ul className="mt-6 flex flex-col divide-y divide-border border-t border-border">
            {pageData.items.map((post) => {
              const date = publishedAt(post) as string;
              return (
                <li key={post.id} className="flex min-w-0 flex-col gap-1 py-4">
                  <div className="flex flex-wrap items-baseline gap-x-3 text-xs text-muted md:text-[13px]">
                    <time dateTime={date}>{formatDate(date, locale, { day: "numeric", month: "short", year: "numeric" })}</time>
                    {post.category && <span>{post.category.name}</span>}
                  </div>
                  <Link href={links.fromPermalink(post.permalink)} className={`min-w-0 break-words font-serif text-[19px] text-foreground no-underline hover:text-primary md:text-[22px] ${FOCUS}`}>
                    {post.title}
                  </Link>
                  {post.subtitle && <p className="text-sm italic text-muted">{post.subtitle}</p>}
                  {post.tags.length > 0 && <p className="text-xs text-muted">{post.tags.map((tag) => `#${tag}`).join(" ")}</p>}
                </li>
              );
            })}
          </ul>
        )}
        {posts.length > 0 && (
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
