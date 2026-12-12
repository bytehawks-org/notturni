import type { Metadata, ResolvingMetadata } from "next";
import { spaceTitleOf, withSiteOpenGraph } from "@/lib/metadata";
import { getTranslations } from "next-intl/server";
import { notFound } from "next/navigation";

import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { LightboxMetadata } from "@/components/Lightbox";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { currentBlogLinks } from "@/lib/blog-links";
import { excerpt, renderMarkdown } from "@/lib/markdown";
import { getPrimaryBlogSlug, getPublicBlog, getPublicBlogConfig, getPublicPage, getPublicPublications, isModuleActive } from "@/lib/server-api";
import { spaceHref, spaceCanonical } from "@/lib/site";
import { hasIntegratedWiki } from "@/lib/space-mode";

interface PageParams {
  blogSlug: string;
  pageSlug: string;
}

/** Public static page of a blog (CLAUDE.md #1, opt-in feature). Unlike the public post
 * ([blogSlug]/[postSlug]/page.tsx), it has no date, tags or category. Static pages
 * are not chronological. */
export async function generateMetadata({
  params,
  searchParams,
}: {
  params: Promise<PageParams>;
  searchParams: Promise<{ locale?: string }>;
}, parent: ResolvingMetadata): Promise<Metadata> {
  const { blogSlug, pageSlug } = await params;
  const { locale = "it" } = await searchParams;
  const [page, blog, primary] = await Promise.all([getPublicPage(blogSlug, pageSlug, locale), getPublicBlog(blogSlug), getPrimaryBlogSlug()]);
  if (!page) return {};
  const description = excerpt(page.content);
  const href = spaceHref(blogSlug, `/pagina/${pageSlug}`, primary);
  return {
    title: await spaceTitleOf({ page: page.title, ...(blog ? { title: blog.title, subtitle: blog.subtitle } : {}) }),
    description,
    alternates: { canonical: spaceCanonical(blog, href) },
    robots: blog?.search_indexing_enabled === false ? { index: false, follow: false } : undefined,
    openGraph: await withSiteOpenGraph(parent, { title: page.title, description, type: "website", url: spaceCanonical(blog, href) }),
  };
}

export default async function PublicBlogPagePage({
  params,
  searchParams,
}: {
  params: Promise<PageParams>;
  searchParams: Promise<{ locale?: string }>;
}) {
  // the `pages` module is off: the page does not exist
  if (!(await isModuleActive("pages"))) notFound();
  const { blogSlug, pageSlug } = await params;
  const { locale = "it" } = await searchParams;
  const [page, blog, links, config, publications] = await Promise.all([
    getPublicPage(blogSlug, pageSlug, locale),
    getPublicBlog(blogSlug),
    currentBlogLinks(blogSlug),
    getPublicBlogConfig(blogSlug),
    getPublicPublications(blogSlug).catch(() => []),
  ]);
  if (!page) notFound();

  const tPost = await getTranslations("Post");
  const html = await renderMarkdown(page.content, {
    mentions: page.mentions_enabled,
    expandImageLabel: tPost("expandImage"),
    copyCodeLabel: tPost("copyCode"),
    copiedCodeLabel: tPost("copiedCode"),
    snippets: page.snippets,
  });

  return (
    <BlogPageShell config={config}>
      <LightboxMetadata items={page.image_metadata} />
      <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog?.title ?? blogSlug} hasMap={blog?.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog?.public_bibliography_enabled} hasMedia={blog?.public_media_enabled} hasLinks={blog?.public_links_enabled} current="posts" hasPublications={publications.length > 0} />
      <main className="mx-auto w-full max-w-2xl flex-1 px-6 py-12">
        <h1 className="font-serif text-5xl font-semibold leading-tight text-foreground">{page.title}</h1>

        <div className="notturni-prose mt-10 text-lg leading-relaxed" dangerouslySetInnerHTML={{ __html: html }} />
      </main>
    </BlogPageShell>
  );
}
