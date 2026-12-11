import { getLocale, getTranslations } from "next-intl/server";
import Link from "next/link";

import { FeedPostCard, type FeedPostCardVariant } from "@/components/FeedPostCard";
import { FillImage } from "@/components/FillImage";
import { PostSubtitle } from "@/components/blog/PublicPostView";
import { SensitiveImage } from "@/components/blog/SensitiveImage";
import { archiveMonthName } from "@/lib/archive";
import { archiveYearsMonths, postDate, postYearMonth } from "@/lib/blog-home-posts";
import { formatDate, readingMinutes } from "@/lib/format";
import { excerpt, renderPost } from "@/lib/markdown";
import type { Post } from "@/lib/types";

/** Props shared by the home views. `posts` is already sorted and filtered by the caller. */
interface HomeViewProps {
  posts: Post[];
  resolvePermalink: (permalink: string) => string;
}

/** Italic subtitle line, rendered only when the subtitle is not blank. */
function Subtitle({ post, className }: { post: Post; className: string }) {
  const text = post.subtitle?.trim();
  return text ? <p className={className}>{text}</p> : null;
}

/** Cover class for a post: a sensitive cover is blurred, as in the magazine card of FeedPostCard. */
const coverBlur = (post: Post) => (post.cover_image_is_sensitive ? "blur-md" : "");

/** `list` view: the feed rows, in the card style chosen by the owner (standard or minimal). */
export async function ListView({ posts, resolvePermalink, variant }: HomeViewProps & { variant: FeedPostCardVariant }) {
  return (
    <>
      {posts.map((post) => (
        <FeedPostCard key={post.id} post={post} showBlog={false} variant={variant} resolvePermalink={resolvePermalink} />
      ))}
    </>
  );
}

/** `masonry` view: cards in CSS columns (1, 2 or 3 columns by breakpoint). */
export async function MasonryView({ posts, resolvePermalink }: HomeViewProps) {
  const locale = await getLocale();
  return (
    <div className="columns-1 gap-6 sm:columns-2 xl:columns-3">
      {posts.map((post) => {
        const permalink = resolvePermalink(post.permalink);
        return (
          <article key={post.id} className="mb-6 flex break-inside-avoid flex-col gap-3 rounded-xl border border-border bg-surface p-4">
            {post.cover_image_url && (
              <Link href={permalink} className="relative block aspect-[4/3] w-full overflow-hidden rounded-lg border border-border">
                <FillImage
                  src={post.cover_image_url}
                  sizes="(min-width: 1280px) 360px, (min-width: 640px) 50vw, 100vw"
                  className={`object-cover ${coverBlur(post)}`}
                />
              </Link>
            )}
            <h3 className="m-0 font-serif text-xl font-medium leading-tight text-pretty">
              <Link href={permalink} className="text-foreground no-underline hover:text-primary">
                {post.title}
              </Link>
            </h3>
            <Subtitle post={post} className="m-0 font-serif text-[15px] italic leading-snug text-muted" />
            <p className="m-0 text-[15px] leading-relaxed text-muted line-clamp-4">{excerpt(post.content, 160)}</p>
            <time dateTime={postDate(post)} className="text-[13px] text-muted">
              {formatDate(postDate(post), locale, { day: "numeric", month: "short", year: "numeric" })}
            </time>
          </article>
        );
      })}
    </div>
  );
}

/** `featured` view: the first post large, the others as compact rows. */
export async function FeaturedView({ posts, resolvePermalink }: HomeViewProps) {
  const [t, locale] = await Promise.all([getTranslations("BlogPage"), getLocale()]);
  const [lead, ...rest] = posts;
  if (!lead) return null;
  const permalink = resolvePermalink(lead.permalink);
  return (
    <div className="flex flex-col">
      <article className="flex flex-col gap-4 border-b border-border pb-8">
        {lead.cover_image_url && (
          <Link href={permalink} className="relative block aspect-[16/9] w-full overflow-hidden rounded-xl border border-border">
            <FillImage
              src={lead.cover_image_url}
              sizes="(min-width: 1184px) 760px, 100vw"
              priority
              className={`object-cover ${coverBlur(lead)}`}
            />
          </Link>
        )}
        <h2 className="m-0 font-serif text-[30px] font-medium leading-[1.15] tracking-tight text-pretty md:text-[34px]">
          <Link href={permalink} className="text-foreground no-underline hover:text-primary">
            {lead.title}
          </Link>
        </h2>
        <Subtitle post={lead} className="m-0 text-lg italic text-muted md:text-xl" />
        <time dateTime={postDate(lead)} className="text-[13px] text-muted">
          {formatDate(postDate(lead), locale, { day: "numeric", month: "long", year: "numeric" })}
        </time>
        <p className="m-0 text-[16px] leading-relaxed text-foreground/80">{excerpt(lead.content, 300)}</p>
        <Link href={permalink} className="text-sm font-medium text-primary no-underline hover:underline">
          {t("readMore")}
        </Link>
      </article>
      {rest.map((post) => (
        <FeedPostCard key={post.id} post={post} showBlog={false} variant="minimal" resolvePermalink={resolvePermalink} />
      ))}
    </div>
  );
}

/** `index` view: a plain list of titles grouped by publication year, no excerpts. */
export async function IndexView({ posts, resolvePermalink }: HomeViewProps) {
  const locale = await getLocale();
  // `posts` is sorted newest first, so the groups keep that order.
  const groups = new Map<number, Post[]>();
  for (const post of posts) {
    const year = postYearMonth(post)?.year ?? 0;
    groups.set(year, [...(groups.get(year) ?? []), post]);
  }
  return (
    <div className="flex flex-col gap-8">
      {[...groups.entries()].map(([year, items]) => (
        <section key={year} className="flex flex-col gap-2">
          <h2 className="border-b border-border pb-2 font-mono text-[12px] uppercase tracking-[.08em] text-muted">
            {year || "—"}
          </h2>
          <ul className="m-0 flex list-none flex-col p-0">
            {items.map((post) => (
              <li key={post.id} className="flex min-w-0 items-baseline gap-4 border-b border-border py-2.5 last:border-0">
                <Link
                  href={resolvePermalink(post.permalink)}
                  className="max-w-[55%] shrink-0 truncate font-serif text-[17px] text-foreground no-underline hover:text-primary"
                >
                  {post.title}
                </Link>
                {post.subtitle?.trim() && (
                  <span className="min-w-0 flex-1 truncate text-[14px] italic text-muted">{post.subtitle.trim()}</span>
                )}
                <time dateTime={postDate(post)} className="ml-auto shrink-0 whitespace-nowrap text-right text-[13px] text-muted">
                  {formatDate(postDate(post), locale, { day: "numeric", month: "short" })}
                </time>
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

/** Archive widget for the right column: years with post counts, the latest year expanded with its months.
 * Links go to the archive page (`{basePath}/archivio`, query `year` and `month`). Counts use all posts of the space. */
export async function ArchiveWidget({ posts, basePath }: { posts: readonly Post[]; basePath: string }) {
  const [t, locale] = await Promise.all([getTranslations("BlogPage"), getLocale()]);
  const years = archiveYearsMonths(posts);
  return (
    <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-[18px] py-4">
      <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("archiveLabel")}</span>
      <ul className="m-0 flex list-none flex-col gap-1 p-0 text-[13px]">
        {years.map((y, index) => (
          <li key={y.year}>
            <Link href={`${basePath}/archivio?year=${y.year}`} className="font-medium text-primary no-underline hover:underline">
              {y.year} ({y.count})
            </Link>
            {index === 0 && (
              <ul className="mt-1 ml-3 flex list-none flex-col gap-0.5 border-l border-border p-0 pl-3">
                {y.months.map((m) => (
                  <li key={m.month}>
                    <Link href={`${basePath}/archivio?year=${y.year}&month=${m.month}`} className="text-primary no-underline hover:underline">
                      {archiveMonthName(locale, m.month)} ({m.count})
                    </Link>
                  </li>
                ))}
              </ul>
            )}
          </li>
        ))}
      </ul>
      <Link href={`${basePath}/archivio`} className="text-[13px] font-medium text-primary no-underline hover:underline">
        {t("archiveAll")}
      </Link>
    </div>
  );
}

/** `stream` view: the posts in full, one after the other. Each body is rendered with its own `idPrefix`, so heading,
 * footnote and gallery ids stay unique on the page. No comments, fragment menu or reading progress here. */
export async function StreamView({ posts, resolvePermalink, basePath }: HomeViewProps & { basePath: string }) {
  const [t, tPage, tPost, locale] = await Promise.all([
    getTranslations("BlogPage"),
    getTranslations("PostPage"),
    getTranslations("Post"),
    getLocale(),
  ]);
  const rendered = await Promise.all(
    posts.map((post, i) =>
      renderPost(post.content, {
        mentions: post.mentions_enabled,
        tags: post.tags,
        notes: post.notes,
        footnoteLabels: { title: tPost("notes"), backToText: tPost("backToText") },
        expandImageLabel: tPost("expandImage"),
        copyCodeLabel: tPost("copyCode"),
        copiedCodeLabel: tPost("copiedCode"),
        idPrefix: `s${i}-`,
        snippets: post.snippets,
      }),
    ),
  );
  return (
    <>
      {posts.map((post, i) => {
        const permalink = resolvePermalink(post.permalink);
        const date = postDate(post);
        return (
          <article key={post.id} data-testid="stream-article" className="border-b border-border py-10 first:pt-6">
            <header className="flex flex-col gap-2">
              <h2 className="font-serif text-[28px] font-medium leading-[1.15] tracking-tight md:text-[34px]">
                <Link href={permalink} className="text-foreground no-underline hover:text-primary">
                  {post.title}
                </Link>
              </h2>
              <PostSubtitle text={post.subtitle} className="" />
              <div className="flex flex-wrap items-center gap-x-3 text-sm text-muted">
                <span className="font-medium text-foreground">{post.author_display_name}</span>
                {date && <span>{formatDate(date, locale)}</span>}
                <span>{tPage("minRead", { min: readingMinutes(post.content) })}</span>
              </div>
            </header>
            {post.cover_image_url && (
              <SensitiveImage
                src={post.cover_image_url}
                alt={post.cover_image_alt_text || post.image_metadata?.[post.cover_image_url]?.alt_text}
                sensitive={post.cover_image_is_sensitive}
                sizes="(min-width: 768px) 680px, 100vw"
                className="mt-6 block aspect-[16/9] w-full overflow-hidden rounded-xl object-cover"
                revealLabel={tPage("revealCover")}
                sensitiveLabel={tPage("sensitiveCover")}
                expandLabel={tPage("expandImage")}
              />
            )}
            <div
              className="notturni-prose notturni-prose--reading mt-6 leading-[1.7]"
              style={{ fontSize: "var(--blog-body-size)" }}
              dangerouslySetInnerHTML={{ __html: rendered[i].html }}
            />
            <Link href={permalink} className="mt-6 inline-block text-[13px] font-medium text-primary no-underline hover:underline">
              {t("streamOpen")}
            </Link>
          </article>
        );
      })}
      <Link href={`${basePath}/archivio`} className="mt-8 inline-block text-sm font-medium text-primary no-underline hover:underline">
        {t("streamArchive")}
      </Link>
    </>
  );
}

/** "Latest posts" widget of the `stream` view: the posts that follow the ones shown in full. Hidden when empty. */
export async function LatestPostsWidget({ posts, resolvePermalink }: HomeViewProps) {
  if (posts.length === 0) return null;
  const [t, locale] = await Promise.all([getTranslations("BlogPage"), getLocale()]);
  return (
    <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-[18px] py-4" data-testid="latest-posts-widget">
      <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("latestPostsLabel")}</span>
      <ul className="m-0 flex list-none flex-col gap-2 p-0 text-[13px]">
        {posts.map((post) => {
          const date = postDate(post);
          return (
            <li key={post.id} className="flex flex-col">
              <Link href={resolvePermalink(post.permalink)} className="font-medium text-primary no-underline hover:underline">
                {post.title}
              </Link>
              {date && <span className="text-xs text-muted">{formatDate(date, locale)}</span>}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
