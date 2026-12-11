import type { getTranslations } from "next-intl/server";
import Image from "next/image";
import Link from "next/link";

import { ArchiveWidget, FeaturedView, IndexView, ListView, MasonryView, StreamView } from "@/components/blog/HomeViews";
import { SensitiveImage } from "@/components/blog/SensitiveImage";
import { FilterChip } from "@/components/ui/Pill";
import { coverFrameClass, coverObjectPosition } from "@/lib/cover-image";
import { blogAddress, isPrimaryBlog, siteHost, siteUrl, subdomainsEnabled } from "@/lib/site";
import type { BlogLinks } from "@/lib/blog-path";
import type { HomeView } from "@/lib/blog-home-view";
import type { Blog, Category, Post } from "@/lib/types";

/** Pieces of the Space home, shared by the default home (`BlogHome`) and by the block layouts of
 * the visual builder (`components/layout/SpaceLayout`). They are synchronous and take the
 * translations of `BlogPage` as `t`: the tests render the home synchronously. */

export type BlogPageT = Awaited<ReturnType<typeof getTranslations<"BlogPage">>>;

const hue = (s: string) => `oklch(0.55 0.06 ${[...s].reduce((a, c) => a + c.charCodeAt(0), 0) % 360})`;

/** Cover (optional), icon, title, subtitle, description and address of the Space. */
export function BlogIdentity({ blog, primarySlug, t, cover = true }: { blog: Blog; primarySlug: string | null; t: BlogPageT; cover?: boolean }) {
  return (
    <>
      {cover && blog.cover_image_url && (
        <SensitiveImage
          src={blog.cover_image_url}
          sensitive={blog.cover_image_is_sensitive}
          priority
          className={`mb-8 block ${coverFrameClass(blog.cover_image_format)} w-full overflow-hidden rounded-xl object-cover`}
          objectPosition={coverObjectPosition(blog.cover_image_focus_y)}
          revealLabel={t("revealCover")}
          sensitiveLabel={t("sensitiveCover")}
          expandLabel={t("expandImage")}
        />
      )}
      <header className="grid gap-6 md:grid-cols-[72px_minmax(0,1fr)] md:gap-7">
        {blog.favicon_url ? (
          <Image src={blog.favicon_url} alt={blog.title} width={72} height={72} className="h-[72px] w-[72px] rounded-2xl object-cover" unoptimized />
        ) : (
          <span
            className="grid h-[72px] w-[72px] place-items-center rounded-2xl font-serif text-3xl text-white"
            style={{ background: hue(blog.slug) }}
            aria-hidden="true"
          >
            {blog.title[0]}
          </span>
        )}
        <div className="flex flex-col gap-2">
          <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[44px]">{blog.title}</h1>
          {blog.subtitle && <p className="text-lg text-muted md:text-xl">{blog.subtitle}</p>}
          {blog.description && <p className="max-w-[680px] text-[15px] leading-relaxed text-foreground/80">{blog.description}</p>}
          <span className="font-mono text-xs text-muted">
            {isPrimaryBlog(blog.slug, primarySlug) ? (subdomainsEnabled() ? siteHost() : siteUrl()) : blogAddress(blog.slug)}
          </span>
        </div>
      </header>
    </>
  );
}

/** Category chips: links to `?category=` on the Space home. */
export function CategoryChips({ categories, active, homeHref, t }: { categories: Category[]; active?: string; homeHref: string; t: BlogPageT }) {
  if (categories.length === 0) return null;
  return (
    <div className="flex gap-1.5 overflow-x-auto">
      <Link href={homeHref} className="no-underline">
        <FilterChip active={!active}>{t("allPosts")}</FilterChip>
      </Link>
      {categories.map((c) => (
        <Link key={c.id} href={`${homeHref}?category=${encodeURIComponent(c.slug)}`} className="no-underline">
          <FilterChip active={active === c.slug}>{c.name}</FilterChip>
        </Link>
      ))}
    </div>
  );
}

/** Posts of the Space in one of the five home views. `posts` is already sorted, filtered and cut. */
export function SpacePostsView({
  posts,
  view,
  cardStyle,
  links,
  t,
}: {
  posts: Post[];
  view: HomeView;
  cardStyle: "standard" | "minimal";
  links: BlogLinks;
  t: BlogPageT;
}) {
  if (posts.length === 0) {
    return <p className="py-10 text-center text-sm text-muted">{t("noPosts")}</p>;
  }
  const props = { posts, resolvePermalink: links.fromPermalink };
  switch (view) {
    case "masonry":
      return <MasonryView {...props} />;
    case "featured":
      return <FeaturedView {...props} />;
    case "index":
      return <IndexView {...props} />;
    case "stream":
      return <StreamView {...props} basePath={links.basePath} />;
    default:
      return <ListView {...props} variant={cardStyle} />;
  }
}

/** Link to the publications of the Space (only when it has some). */
export function PublicationsWidget({ basePath, t }: { basePath: string; t: BlogPageT }) {
  return (
    <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-[18px] py-4">
      <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("publications")}</span>
      <Link href={`${basePath}/pub`} className="text-[13px] font-medium text-primary no-underline hover:underline">
        {t("publicationsLink")}
      </Link>
    </div>
  );
}

/** "About the Space": number of posts, language, bibliography and RSS links. */
export function AboutWidget({ blog, postsCount, basePath, t }: { blog: Blog; postsCount: number; basePath: string; t: BlogPageT }) {
  return (
    <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-[18px] py-4">
      <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("aboutBlog")}</span>
      <span className="text-[13px] leading-relaxed text-muted">
        {t("postsCount", { count: postsCount })} · {t("language", { lang: blog.default_locale.toUpperCase() })}
      </span>
      <Link href={`${basePath}/bibliografia`} className="text-[13px] font-medium text-primary no-underline hover:underline">
        {t("bibliographyLink")}
      </Link>
      <Link href={`${basePath}/feed.xml`} className="text-[13px] font-medium text-primary no-underline hover:underline">
        {t("rssLink")}
      </Link>
    </div>
  );
}

export { ArchiveWidget };
