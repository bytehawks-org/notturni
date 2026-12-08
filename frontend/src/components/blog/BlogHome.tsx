import type { Metadata, ResolvingMetadata } from "next";
import { spaceIcons, spaceTitleOf, withSiteOpenGraph } from "@/lib/metadata";
import { getTranslations } from "next-intl/server";
import Image from "next/image";
import Link from "next/link";
import { notFound } from "next/navigation";

import { AccessGate } from "@/components/blog/AccessGate";
import { AccessRequiredError } from "@/lib/access-required";
import { ArchiveWidget, FeaturedView, IndexView, LatestPostsWidget, ListView, MasonryView, StreamView } from "@/components/blog/HomeViews";
import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { NewsletterSignup } from "@/components/NewsletterSignup";
import { SensitiveImage } from "@/components/blog/SensitiveImage";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { FilterChip } from "@/components/ui/Pill";
import { blogAddress, isPrimaryBlog, siteHost, siteUrl, subdomainsEnabled } from "@/lib/site";
import { currentBlogLinks } from "@/lib/blog-links";
import { blogCardStyle, blogHomeView, blogStreamCount } from "@/lib/blog-home-view";
import { sortPostsByDate } from "@/lib/blog-home-posts";
import { coverFrameClass, coverObjectPosition } from "@/lib/cover-image";
import { childrenOf } from "@/lib/outline-tree";
import { effectiveDisplayMode } from "@/lib/space-mode";
import { getPrimaryBlogSlug, getPublicOutline, getPublicPublications, getPublicBlog, getPublicBlogCategories, getPublicBlogConfig, getPublicBlogPosts } from "@/lib/server-api";

export interface BlogHomeProps {
  blogSlug: string;
  category?: string;
}

/** Metadata for the blog home page. With `root`, the canonical URL and feeds are the platform ones (`/`, `/feed.xml`,
 * `/atom.xml`). The primary blog then has a single canonical URL. */
export async function blogHomeMetadata(
  { blogSlug, root = false }: { blogSlug: string; root?: boolean },
  parent: ResolvingMetadata,
): Promise<Metadata> {
  let blog;
  try {
    blog = await getPublicBlog(blogSlug, { gate: true });
  } catch (e) {
    // gated content: nothing to describe, and nothing to index
    if (e instanceof AccessRequiredError) return { robots: { index: false, follow: false } };
    throw e;
  }
  if (!blog) return {};
  const description = blog.description ?? blog.subtitle ?? undefined;
  const url = root ? "/" : `/${blogSlug}`;
  return {
    title: await spaceTitleOf({ title: blog.title, subtitle: blog.subtitle }),
    icons: spaceIcons(blog.favicon_url),
    description,
    alternates: {
      canonical: url,
      types: root
        ? { "application/rss+xml": "/feed.xml", "application/atom+xml": "/atom.xml" }
        : { "application/rss+xml": `/${blogSlug}/feed.xml`, "application/atom+xml": `/${blogSlug}/atom.xml` },
    },
    robots: blog.search_indexing_enabled ? undefined : { index: false, follow: false },
    openGraph: await withSiteOpenGraph(parent, { title: blog.title, description, type: "website", url }),
  };
}

const hue = (s: string) => `oklch(0.55 0.06 ${[...s].reduce((a, c) => a + c.charCodeAt(0), 0) % 360})`;

/** Public blog home page (mockup 3f): hero with initial, title, subtitle and
 * description, category chips, and the post feed. Custom palette comes from
 * BlogPageShell. Authors, publications and newsletter arrive with B1/B9. */
export async function BlogHome({ blogSlug, category }: BlogHomeProps) {
  let loaded;
  try {
    loaded = await Promise.all([
      getPublicBlog(blogSlug, { gate: true }),
      getPublicBlogPosts(blogSlug, { gate: true }),
      getPublicBlogCategories(blogSlug),
      getPublicBlogConfig(blogSlug),
      getTranslations("BlogPage"),
      currentBlogLinks(blogSlug),
      getPrimaryBlogSlug(),
    ]);
  } catch (e) {
    // members blog, anonymous caller: the server sends no content; the client gate loads it for a signed-in reader
    if (e instanceof AccessRequiredError) {
      return <AccessGate kind="blog" blogSlug={blogSlug} basePath={(await currentBlogLinks(blogSlug)).basePath} />;
    }
    throw e;
  }
  const [blog, posts, categories, config, t, links, primarySlug] = loaded;
  const basePath = links.basePath;
  if (!blog) notFound();
  const hasPublications = (await getPublicPublications(blogSlug).catch(() => [])).length > 0;
  if (blogIsOffline(blog)) {
    return (
      <BlogPageShell config={config}>
        <BlogHeader blogSlug={blogSlug} basePath={basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="posts" />
        <BlogStateNotice blog={blog} />
      </BlogPageShell>
    );
  }
  if (effectiveDisplayMode(blog) !== "feed") {
    // Wiki and docs Spaces: the home is the Space index (top-level sections with their subpages)
    const tSpace = await getTranslations("SpacePage");
    const outline = await getPublicOutline(blogSlug, blog.default_locale).catch(() => []);
    const roots = childrenOf(outline, null);
    return (
      <BlogPageShell config={config}>
        <BlogHeader blogSlug={blogSlug} basePath={basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="posts" actions={<BlogHeaderActions slug={blogSlug} />} />
        <main className="mx-auto w-full max-w-[1000px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
          <header className="flex flex-col gap-2">
            <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[44px]">{blog.title}</h1>
            {blog.subtitle && <p className="text-lg text-muted md:text-xl">{blog.subtitle}</p>}
            {blog.description && <p className="max-w-[680px] text-[15px] leading-relaxed text-foreground/80">{blog.description}</p>}
          </header>
          {roots.length === 0 ? (
            <p className="py-10 text-sm text-muted">{tSpace("noPages")}</p>
          ) : (
            <div className="mt-10 grid gap-5 sm:grid-cols-2">
              {roots.map((root) => (
                <section key={root.id} className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-5 py-4">
                  <h2 className="font-serif text-xl">
                    <Link href={`${basePath}/${root.slug}`} className="text-foreground no-underline hover:text-primary">
                      {root.title}
                    </Link>
                  </h2>
                  <ul className="flex flex-col gap-1 text-[14px]">
                    {childrenOf(outline, root.id).map((child) => (
                      <li key={child.id}>
                        <Link href={`${basePath}/${child.slug}`} className="text-primary no-underline hover:underline">
                          {child.title}
                        </Link>
                      </li>
                    ))}
                  </ul>
                </section>
              ))}
            </div>
          )}
        </main>
      </BlogPageShell>
    );
  }
  if (!posts) notFound();
  // Newest first (published_at, falling back to created_at), then the optional category filter.
  const sorted = sortPostsByDate(posts);
  const visible = category ? sorted.filter((p) => p.category?.slug === category) : sorted;
  const view = blogHomeView(config);
  const cardStyle = blogCardStyle(config);
  const streamCount = blogStreamCount(config);
  const viewProps = { posts: visible, resolvePermalink: links.fromPermalink };

  return (
    <BlogPageShell config={config}>
      <BlogHeader blogSlug={blogSlug} basePath={basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="posts" actions={<BlogHeaderActions slug={blogSlug} />} />
      <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        {blog.cover_image_url && (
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
            <Image
              src={blog.favicon_url}
              alt={blog.title}
              width={72}
              height={72}
              className="h-[72px] w-[72px] rounded-2xl object-cover"
              unoptimized
            />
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
            <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[44px]">
              {blog.title}
            </h1>
            {blog.subtitle && <p className="text-lg text-muted md:text-xl">{blog.subtitle}</p>}
            {blog.description && <p className="max-w-[680px] text-[15px] leading-relaxed text-foreground/80">{blog.description}</p>}
            <span className="font-mono text-xs text-muted">
              {isPrimaryBlog(blog.slug, primarySlug) ? (subdomainsEnabled() ? siteHost() : siteUrl()) : blogAddress(blog.slug)}
            </span>
          </div>
        </header>

        <div className="mt-10 grid gap-10 lg:grid-cols-[minmax(0,1fr)_300px] lg:gap-16">
          <section className="min-w-0">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-3">
              <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("latest")}</span>
              {categories.length > 0 && (
                <div className="flex gap-1.5 overflow-x-auto">
                  <Link href={links.homeHref} className="no-underline">
                    <FilterChip active={!category}>{t("allPosts")}</FilterChip>
                  </Link>
                  {categories.map((c) => (
                    <Link key={c.id} href={`${links.homeHref}?category=${encodeURIComponent(c.slug)}`} className="no-underline">
                      <FilterChip active={category === c.slug}>{c.name}</FilterChip>
                    </Link>
                  ))}
                </div>
              )}
            </div>
            {visible.length === 0 ? (
              <p className="py-10 text-center text-sm text-muted">{t("noPosts")}</p>
            ) : view === "masonry" ? (
              <MasonryView {...viewProps} />
            ) : view === "featured" ? (
              <FeaturedView {...viewProps} />
            ) : view === "index" ? (
              <IndexView {...viewProps} />
            ) : view === "stream" ? (
              <StreamView {...viewProps} posts={visible.slice(0, streamCount)} basePath={basePath} />
            ) : (
              <ListView {...viewProps} variant={cardStyle} />
            )}
          </section>
          <aside className="flex flex-col gap-6 text-sm">
            {hasPublications && (
              <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-[18px] py-4">
                <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("publications")}</span>
                <Link href={`${basePath}/pub`} className="text-[13px] font-medium text-primary no-underline hover:underline">
                  {t("publicationsLink")}
                </Link>
              </div>
            )}
            {view === "stream" && <LatestPostsWidget posts={visible.slice(streamCount, streamCount + 5)} resolvePermalink={links.fromPermalink} />}
            {sorted.length > 0 && <ArchiveWidget posts={sorted} basePath={basePath} />}
            <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-[18px] py-4">
              <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("aboutBlog")}</span>
              <span className="text-[13px] leading-relaxed text-muted">
                {t("postsCount", { count: posts.length })} · {t("language", { lang: blog.default_locale.toUpperCase() })}
              </span>
              <Link href={`${basePath}/bibliografia`} className="text-[13px] font-medium text-primary no-underline hover:underline">
                {t("bibliographyLink")}
              </Link>
              <Link href={`${basePath}/feed.xml`} className="text-[13px] font-medium text-primary no-underline hover:underline">
                {t("rssLink")}
              </Link>
            </div>
            <NewsletterSignup blogSlug={blogSlug} variant="blog" />
          </aside>
        </div>
      </main>
    </BlogPageShell>
  );
}
