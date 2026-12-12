import { NewsletterSignup } from "@/components/NewsletterSignup";
import {
  AboutWidget,
  ArchiveWidget,
  BlogIdentity,
  CategoryChips,
  PublicationsWidget,
  SpacePostsView,
  type BlogPageT,
} from "@/components/blog/BlogHomeParts";
import { WikiIndex } from "@/components/space/WikiIndex";
import { BlockTitle, LayoutGrid, commonBlock, type BlockRenderer } from "@/components/layout/LayoutBlocks";
import { blogCardStyle } from "@/lib/blog-home-view";
import type { BlogLinks } from "@/lib/blog-path";
import type { HomeView } from "@/lib/blog-home-view";
import { SPACE_VIEWS, postFilters } from "@/lib/layout";
import type { Blog, BlogConfig, Category, LayoutBlock, OutlineNode, PageLayout, Post, SnippetResult } from "@/lib/types";
import type { ReactNode } from "react";

/** Data of the Space home, loaded once by `BlogHome` and shared by all the blocks. */
export interface SpaceLayoutCtx {
  blog: Blog;
  /** Published articles of the Space, newest first. */
  posts: Post[];
  categories: Category[];
  config: BlogConfig | null;
  links: BlogLinks;
  primarySlug: string | null;
  hasPublications: boolean;
  /** `?category=` of the page. */
  category?: string;
  t: BlogPageT;
  /** The page's own content, placed by the `content` block (category page). */
  content?: ReactNode;
  /** Index of the sections (wiki and docs Spaces), for the `index` block. */
  outline?: OutlineNode[];
  /** Label of an empty index. */
  noPagesLabel?: string;
}

/** Posts of a `posts` block: fixed or page filters, then the limit. */
export function blockPosts(block: LayoutBlock, posts: Post[], query: { category?: string }): Post[] {
  const { tag, category } = postFilters(block, query);
  const wantedTag = tag?.toLowerCase();
  return posts
    .filter((p) => !category || p.category?.slug === category)
    .filter((p) => !wantedTag || p.tags.some((t) => t.toLowerCase() === wantedTag))
    .slice(0, block.limit ?? 10);
}

/** A Space page built with the visual builder. */
export async function SpaceLayout({ layout, snippets, ctx }: { layout: PageLayout; snippets: SnippetResult[]; ctx: SpaceLayoutCtx }) {
  const render: BlockRenderer = async (block) => {
    const common = await commonBlock(block, snippets, render);
    if (common !== null) return common;
    switch (block.type) {
      case "content":
        return ctx.content ?? null;
      case "index":
        return (
          <section className="min-w-0">
            <BlockTitle title={block.title} />
            <WikiIndex outline={ctx.outline ?? []} basePath={ctx.links.basePath} emptyLabel={ctx.noPagesLabel ?? ""} />
          </section>
        );
      case "identity":
        return <BlogIdentity blog={ctx.blog} primarySlug={ctx.primarySlug} cover={block.cover !== false} t={ctx.t} />;
      case "categories":
        return <CategoryChips categories={ctx.categories} active={ctx.category} homeHref={ctx.links.homeHref} t={ctx.t} />;
      case "posts": {
        const view = ((SPACE_VIEWS as readonly string[]).includes(block.view ?? "") ? block.view : "list") as HomeView;
        return (
          <section className="min-w-0">
            <BlockTitle title={block.title} />
            <SpacePostsView
              posts={blockPosts(block, ctx.posts, { category: ctx.category })}
              view={view}
              cardStyle={blogCardStyle(ctx.config)}
              links={ctx.links}
              t={ctx.t}
            />
          </section>
        );
      }
      case "archive":
        return ctx.posts.length > 0 ? <ArchiveWidget posts={ctx.posts} basePath={ctx.links.basePath} /> : null;
      case "about":
        return <AboutWidget blog={ctx.blog} postsCount={ctx.posts.length} basePath={ctx.links.basePath} t={ctx.t} />;
      case "publications":
        return ctx.hasPublications ? <PublicationsWidget basePath={ctx.links.basePath} t={ctx.t} /> : null;
      case "newsletter":
        return <NewsletterSignup blogSlug={ctx.blog.slug} variant="blog" />;
      default:
        // a type this frontend does not know (newer backend): nothing
        return null;
    }
  };
  return <LayoutGrid layout={layout} render={render} />;
}
