import type { Metadata, ResolvingMetadata } from "next";
import { spaceIcons, spaceTitleOf, withSiteOpenGraph } from "@/lib/metadata";
import { getTranslations } from "next-intl/server";
import { notFound } from "next/navigation";

import { AccessGate } from "@/components/blog/AccessGate";
import { AccessRequiredError } from "@/lib/access-required";
import { ArchiveWidget, LatestPostsWidget } from "@/components/blog/HomeViews";
import { AboutWidget, BlogIdentity, CategoryChips, PublicationsWidget, SpacePostsView } from "@/components/blog/BlogHomeParts";
import { SpaceLayout } from "@/components/layout/SpaceLayout";
import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { NewsletterSignup } from "@/components/NewsletterSignup";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { WikiIndex } from "@/components/space/WikiIndex";
import { currentBlogLinks } from "@/lib/blog-links";
import { blogCardStyle, blogHomeView, blogStreamCount } from "@/lib/blog-home-view";
import { sortPostsByDate } from "@/lib/blog-home-posts";
import { articlesOf, effectiveDisplayMode, hasIntegratedWiki } from "@/lib/space-mode";
import { getPrimaryBlogSlug, getPublicOutline, getPublicPublications, getPublicBlog, getPublicBlogCategories, getPublicBlogConfig, getPublicBlogPosts, getPageLayout } from "@/lib/server-api";
import { spaceCanonical } from "@/lib/site";

export interface BlogHomeProps {
  blogSlug: string;
  category?: string;
  /** Token of a draft of the builder (`?layout_preview=`), shown in place of the saved layout. */
  preview?: string;
}

/** The layout of the Space page: `category` when the home is filtered by category (falling back to
 * the home layout), else `home`; the preview draft wins over the saved one. */
async function spacePageLayout(blogSlug: string, category: string | undefined, preview: string | undefined) {
  if (category) {
    const layout = await getPageLayout("category", blogSlug, preview);
    if (layout) return { page: "category" as const, layout };
  }
  const layout = await getPageLayout("home", blogSlug, preview);
  return layout ? { page: "home" as const, layout } : null;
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
  const url = root ? "/" : spaceCanonical(blog, `/${blogSlug}`);
  const feeds = (name: string) => (root ? `/${name}` : spaceCanonical(blog, `/${blogSlug}/${name}`));
  return {
    title: await spaceTitleOf({ title: blog.title, subtitle: blog.subtitle }),
    icons: spaceIcons(blog.favicon_url),
    description,
    alternates: {
      canonical: url,
      types: { "application/rss+xml": feeds("feed.xml"), "application/atom+xml": feeds("atom.xml") },
    },
    robots: blog.search_indexing_enabled ? undefined : { index: false, follow: false },
    openGraph: await withSiteOpenGraph(parent, { title: blog.title, description, type: "website", url }),
  };
}

/** Public blog home page (mockup 3f): hero with initial, title, subtitle and
 * description, category chips, and the post feed. Custom palette comes from
 * BlogPageShell. Authors, publications and newsletter arrive with B1/B9. */
export async function BlogHome({ blogSlug, category, preview }: BlogHomeProps) {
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
        <BlogHeader blogSlug={blogSlug} basePath={basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="posts" />
        <BlogStateNotice blog={blog} />
      </BlogPageShell>
    );
  }
  if (effectiveDisplayMode(blog) !== "feed") {
    // Wiki and docs Spaces: the home is the Space index (top-level sections with their subpages)
    const tSpace = await getTranslations("SpacePage");
    const outline = await getPublicOutline(blogSlug, blog.default_locale).catch(() => []);
    const wikiHeader = (
      <BlogHeader blogSlug={blogSlug} basePath={basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="posts" actions={<BlogHeaderActions slug={blogSlug} />} />
    );
    // visual builder: a saved home layout replaces the index page (the `index` block places the index)
    const wikiLayout = await getPageLayout("home", blogSlug, preview);
    if (wikiLayout?.layout) {
      return (
        <BlogPageShell config={config}>
          {wikiHeader}
          <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
            <SpaceLayout
              layout={wikiLayout.layout}
              snippets={wikiLayout.snippets}
              ctx={{ blog, posts: sortPostsByDate(posts ?? []), categories, config, links, primarySlug, hasPublications, category, t, outline, noPagesLabel: tSpace("noPages") }}
            />
          </main>
        </BlogPageShell>
      );
    }
    return (
      <BlogPageShell config={config}>
        {wikiHeader}
        <main className="mx-auto w-full max-w-[1000px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
          <header className="flex flex-col gap-2">
            <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[44px]">{blog.title}</h1>
            {blog.subtitle && <p className="text-lg text-muted md:text-xl">{blog.subtitle}</p>}
            {blog.description && <p className="max-w-[680px] text-[15px] leading-relaxed text-foreground/80">{blog.description}</p>}
          </header>
          <WikiIndex outline={outline} basePath={basePath} emptyLabel={tSpace("noPages")} />
        </main>
      </BlogPageShell>
    );
  }
  if (!posts) notFound();
  // Newest first (published_at, falling back to created_at), then the optional category filter.
  // a blog with its integrated wiki: the home lists the articles, the pages have their own index
  const sorted = sortPostsByDate(articlesOf(blog, posts));
  const visible = category ? sorted.filter((p) => p.category?.slug === category) : sorted;
  const view = blogHomeView(config);
  const cardStyle = blogCardStyle(config);
  const streamCount = blogStreamCount(config);

  const header = (
    <BlogHeader blogSlug={blogSlug} basePath={basePath} homeHref={links.homeHref} name={blog.title} hasMap={blog.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog.public_bibliography_enabled} hasMedia={blog.public_media_enabled} hasLinks={blog.public_links_enabled} hasPublications={hasPublications} current="posts" actions={<BlogHeaderActions slug={blogSlug} />} />
  );
  // visual builder: a saved layout replaces the default page (home, or home filtered by category)
  const built = await spacePageLayout(blogSlug, category, preview);
  if (built?.layout.layout) {
    // the category page: its own content is the filtered list, placed by the `content` block
    const content =
      built.page === "category" ? (
        <section className="min-w-0">
          <SpacePostsView posts={visible} view={view === "stream" ? "list" : view} cardStyle={cardStyle} links={links} t={t} />
        </section>
      ) : undefined;
    return (
      <BlogPageShell config={config}>
        {header}
        <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
          <SpaceLayout
            layout={built.layout.layout}
            snippets={built.layout.snippets}
            ctx={{ blog, posts: sorted, categories, config, links, primarySlug, hasPublications, category, t, content }}
          />
        </main>
      </BlogPageShell>
    );
  }

  return (
    <BlogPageShell config={config}>
      {header}
      <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <BlogIdentity blog={blog} primarySlug={primarySlug} t={t} />

        <div className="mt-10 grid gap-10 lg:grid-cols-[minmax(0,1fr)_300px] lg:gap-16">
          <section className="min-w-0">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-3">
              <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("latest")}</span>
              <CategoryChips categories={categories} active={category} homeHref={links.homeHref} t={t} />
            </div>
            <SpacePostsView posts={view === "stream" ? visible.slice(0, streamCount) : visible} view={view} cardStyle={cardStyle} links={links} t={t} />
          </section>
          <aside className="flex flex-col gap-6 text-sm">
            {hasPublications && <PublicationsWidget basePath={basePath} t={t} />}
            {view === "stream" && <LatestPostsWidget posts={visible.slice(streamCount, streamCount + 5)} resolvePermalink={links.fromPermalink} />}
            {sorted.length > 0 && <ArchiveWidget posts={sorted} basePath={basePath} />}
            <AboutWidget blog={blog} postsCount={posts.length} basePath={basePath} t={t} />
            <NewsletterSignup blogSlug={blogSlug} variant="blog" />
          </aside>
        </div>
      </main>
    </BlogPageShell>
  );
}
