import { BlogDirectoryList } from "@/components/home/BlogDirectory";
import { Manifesto } from "@/components/home/Manifesto";
import { PlatformFeed, StartCard } from "@/components/home/PlatformFeed";
import { TrendingTags } from "@/components/home/TrendingTags";
import { FeaturedView, IndexView, MasonryView } from "@/components/blog/HomeViews";
import { FeedPostCard } from "@/components/FeedPostCard";
import { BlockTitle, LayoutGrid, commonBlock, type BlockRenderer } from "@/components/layout/LayoutBlocks";
import { NewsletterSignup } from "@/components/NewsletterSignup";
import { postFilters } from "@/lib/layout";
import { getFeedLocales, getPublicBlogs, getPublicFeed, getTrendingTags } from "@/lib/server-api";
import type { LayoutBlock, PageLayout, SnippetResult } from "@/lib/types";
import type { ReactNode } from "react";

export interface PlatformQuery {
  tag?: string;
  category?: string;
  locale?: string;
  followingTab: boolean;
}

const identity = (permalink: string) => permalink;

/** A platform page built with the visual builder. Each block loads its own data (cached fetches);
 * `content` is the page's own content (directory, tag list, filtered feed), placed by the `content` block. */
export async function PlatformLayout({
  layout,
  snippets,
  query,
  content,
}: {
  layout: PageLayout;
  snippets: SnippetResult[];
  query: PlatformQuery;
  content?: ReactNode;
}) {
  // the blog directory gives the titles of the feed cards: loaded once, as many as the largest block needs
  const blogsLimit = Math.max(6, ...layoutBlocks(layout).filter((b) => b.type === "blogs").map((b) => b.limit ?? 6));
  const blogs = await getPublicBlogs({ limit: blogsLimit, sort: "active" }).catch(() => []);
  const blogTitles = new Map(blogs.map((b) => [b.slug, b.title]));

  const render: BlockRenderer = async (block) => {
    const common = await commonBlock(block, snippets, render);
    if (common !== null) return common;
    switch (block.type) {
      case "content":
        return content ?? null;
      case "manifesto":
        // the manifesto is full width in the default home; inside the grid it keeps its own layout
        return <Manifesto />;
      case "trending": {
        const tags = await getTrendingTags({ days: 7, limit: block.limit ?? 8 }).catch(() => []);
        return <TrendingTags tags={tags} active={query.tag} />;
      }
      case "feed": {
        const [posts, feedLocales] = await Promise.all([
          getPublicFeed({ limit: block.limit ?? 20, tag: query.tag, category: query.category, locale: query.locale }).catch(() => []),
          getFeedLocales().catch(() => []),
        ]);
        return (
          <div className="flex flex-col gap-5">
            <PlatformFeed posts={posts} blogTitles={blogTitles} feedLocales={feedLocales} {...query} />
          </div>
        );
      }
      case "posts": {
        const { tag, category } = postFilters(block, query);
        const locale = block.filterable && query.locale ? query.locale : block.locale;
        const posts = await getPublicFeed({ limit: block.limit ?? 10, tag, category, locale }).catch(() => []);
        const props = { posts, resolvePermalink: identity };
        const view =
          block.view === "masonry" ? (
            <MasonryView {...props} />
          ) : block.view === "featured" ? (
            <FeaturedView {...props} />
          ) : block.view === "index" ? (
            <IndexView {...props} />
          ) : (
            <div className="flex flex-col">
              {posts.map((post) => (
                <FeedPostCard key={post.id} post={post} blogTitle={blogTitles.get(post.blog_slug)} />
              ))}
            </div>
          );
        return (
          <section className="min-w-0">
            <BlockTitle title={block.title} />
            {view}
          </section>
        );
      }
      case "blogs": {
        const list = blogs.slice(0, block.limit ?? 6);
        return <BlogDirectoryList blogs={list} total={list.length} />;
      }
      case "start":
        return <StartCard />;
      case "newsletter":
        return <NewsletterSignup variant="platform" />;
      default:
        return null;
    }
  };
  // a manifesto at the top is the full-width band of the default home; elsewhere it stays in its column
  const band = layout.main[0]?.type === "manifesto";
  const rest = band ? { ...layout, main: layout.main.slice(1) } : layout;
  return (
    <>
      {band && <Manifesto />}
      {rest.main.length + rest.aside.length > 0 && (
        <div className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-8 lg:px-12 lg:py-11">
          <LayoutGrid layout={rest} render={render} wideAside />
        </div>
      )}
    </>
  );
}

function layoutBlocks(layout: PageLayout): LayoutBlock[] {
  return [...layout.main, ...layout.aside, ...layout.main.flatMap((b) => (b.columns ?? []).flat())];
}
