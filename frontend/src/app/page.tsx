import type { Metadata, ResolvingMetadata } from "next";
import { withSiteOpenGraph } from "@/lib/metadata";

import { BlogDirectoryList } from "@/components/home/BlogDirectory";
import { Manifesto } from "@/components/home/Manifesto";
import { PlatformFeed, StartCard } from "@/components/home/PlatformFeed";
import { TrendingTags } from "@/components/home/TrendingTags";
import { PlatformLayout } from "@/components/layout/PlatformLayout";
import { NewsletterSignup } from "@/components/NewsletterSignup";
import { SiteHeader } from "@/components/SiteHeader";
import { SiteFooter } from "@/components/shell/SiteFooter";
import { BlogHome, blogHomeMetadata } from "@/components/blog/BlogHome";
import {
  getFeedLocales,
  getPageLayout,
  getPrimaryBlogSlug,
  getPublicBlogs,
  getPublicFeed,
  getTrendingTags,
} from "@/lib/server-api";

/** In solo mode with a primary blog, the home `/` is the blog home (same canonical, same feeds). Otherwise it is the platform home. */
export async function generateMetadata(_props: unknown, parent: ResolvingMetadata): Promise<Metadata> {
  const primary = await getPrimaryBlogSlug();
  if (primary) return blogHomeMetadata({ blogSlug: primary, root: true }, parent);
  return {
    alternates: {
      canonical: "/",
      types: { "application/rss+xml": "/feed.xml", "application/atom+xml": "/atom.xml" },
    },
    openGraph: await withSiteOpenGraph(parent, { type: "website", url: "/" }),
  };
}

/** Platform home (mockup 4a desktop / 4b mobile): manifesto, trends,
 * feed with tag/category/language filters, "Seguiti" tab (client, requires
 * a session), blog directory in the sidebar. "Pubblicazioni in corso" arrives with B9. */
export default async function Home({
  searchParams,
}: {
  searchParams: Promise<{
    tag?: string;
    category?: string;
    locale?: string;
    tab?: string;
    layout_preview?: string;
  }>;
}) {
  const { tag, category, locale, tab, layout_preview: preview } = await searchParams;
  const primary = await getPrimaryBlogSlug();
  if (primary) return <BlogHome blogSlug={primary} category={category} preview={preview} />;
  const followingTab = tab === "following";
  // visual builder: the saved layout replaces the default home; with `?category=` the `category`
  // layout comes first, its `content` block being the filtered feed
  const categoryLayout = category ? await getPageLayout("category", null, preview) : null;
  const layout = categoryLayout ?? (await getPageLayout("home", null, preview));
  if (layout?.layout) {
    let content;
    if (categoryLayout) {
      const [posts, blogs, feedLocales] = await Promise.all([
        getPublicFeed({ limit: 20, tag, category, locale }).catch(() => []),
        getPublicBlogs({ limit: 24, sort: "active" }).catch(() => []),
        getFeedLocales().catch(() => []),
      ]);
      content = (
        <div className="flex flex-col gap-5">
          <PlatformFeed
            posts={posts}
            blogTitles={new Map(blogs.map((b) => [b.slug, b.title]))}
            feedLocales={feedLocales}
            tag={tag}
            category={category}
            locale={locale}
            followingTab={followingTab}
          />
        </div>
      );
    }
    return (
      <>
        <SiteHeader />
        <PlatformLayout layout={layout.layout} snippets={layout.snippets} query={{ tag, category, locale, followingTab }} content={content} />
        <SiteFooter />
      </>
    );
  }
  const [posts, trending, blogs, feedLocales] = await Promise.all([
    getPublicFeed({ limit: 20, tag, category, locale }).catch(() => []),
    getTrendingTags({ days: 7, limit: 8 }).catch(() => []),
    getPublicBlogs({ limit: 6, sort: "active" }).catch(() => []),
    getFeedLocales().catch(() => []),
  ]);
  const blogTitles = new Map(blogs.map((b) => [b.slug, b.title]));

  return (
    <>
      <SiteHeader />
      <Manifesto />
      <div className="mx-auto grid w-full max-w-[1184px] gap-10 px-5 py-8 lg:grid-cols-[minmax(0,1fr)_320px] lg:gap-16 lg:px-12 lg:py-11">
        <main className="flex min-w-0 flex-col gap-5">
          <TrendingTags tags={trending} active={tag} />
          <PlatformFeed
            posts={posts}
            blogTitles={blogTitles}
            feedLocales={feedLocales}
            tag={tag}
            category={category}
            locale={locale}
            followingTab={followingTab}
          />
        </main>
        <aside className="flex flex-col gap-8 text-sm">
          <BlogDirectoryList blogs={blogs} total={blogs.length} />
          <StartCard />
          <NewsletterSignup variant="platform" />
        </aside>
      </div>
      <SiteFooter />
    </>
  );
}
