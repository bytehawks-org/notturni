import type { Metadata, ResolvingMetadata } from "next";
import { spaceTitleOf, withSiteOpenGraph } from "@/lib/metadata";
import { getTranslations } from "next-intl/server";
import { notFound } from "next/navigation";

import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { PublicIndexHeader } from "@/components/blog/PublicIndexHeader";
import { PublicEmptyState } from "@/components/blog/PublicIndexParts";
import { PublicMapGraph } from "@/components/graph/PublicMapGraph";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { currentBlogLinks } from "@/lib/blog-links";
import { getPrimaryBlogSlug, getPublicBlog, getPublicBlogConfig, getPublicBlogGraph, getPublicPublications, isModuleActive } from "@/lib/server-api";
import { spaceHref, spaceCanonical } from "@/lib/site";
import { hasIntegratedWiki } from "@/lib/space-mode";

interface PageParams {
  blogSlug: string;
}

export async function generateMetadata({ params }: { params: Promise<PageParams> }, parent: ResolvingMetadata): Promise<Metadata> {
  const { blogSlug } = await params;
  const [blog, t, primary] = await Promise.all([getPublicBlog(blogSlug), getTranslations("BlogNav"), getPrimaryBlogSlug()]);
  if (!blog) return { title: await spaceTitleOf({ page: t("map") }) };
  const title = await spaceTitleOf({ page: t("map"), title: blog.title, subtitle: blog.subtitle });
  const href = spaceHref(blogSlug, "/mappa", primary);
  return {
    title,
    alternates: { canonical: spaceCanonical(blog, href) },
    robots: blog.search_indexing_enabled ? undefined : { index: false, follow: false },
    openGraph: await withSiteOpenGraph(parent, { title, type: "website", url: spaceCanonical(blog, href) }),
  };
}

/** /{blog}/mappa: the link map of the Space. It is public only if the owner enabled it.
 * When the map is disabled, the backend responds 404 and the page does not exist (`notFound`). */
export default async function BlogMapPage({ params }: { params: Promise<PageParams> }) {
  // the `graph` module is off: the page does not exist
  if (!(await isModuleActive("graph"))) notFound();
  const { blogSlug } = await params;
  const [blog, graph, config, t, links] = await Promise.all([
    getPublicBlog(blogSlug),
    getPublicBlogGraph(blogSlug),
    getPublicBlogConfig(blogSlug),
    getTranslations("PublicMapPage"),
    currentBlogLinks(blogSlug),
  ]);
  if (!blog || !blog.public_map_enabled) notFound();
  const hasPublications = (await getPublicPublications(blogSlug).catch(() => [])).length > 0;
  if (blogIsOffline(blog)) {
    return (
      <BlogPageShell config={config}>
        <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasPublications={hasPublications} hasWiki={hasIntegratedWiki(blog)} hasMap current="map" />
        <BlogStateNotice blog={blog} />
      </BlogPageShell>
    );
  }
  if (!graph) notFound();

  return (
    <BlogPageShell config={config}>
      <BlogHeader blogSlug={blogSlug} basePath={links.basePath} homeHref={links.homeHref} name={blog.title} hasPublications={hasPublications} hasWiki={hasIntegratedWiki(blog)} hasMap current="map" actions={<BlogHeaderActions slug={blogSlug} />} />
      <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <PublicIndexHeader title={t("title")} description={t("subtitle", { nodes: graph.nodes.length, edges: graph.edges.length })} />
        {graph.nodes.length === 0 ? (
          <PublicEmptyState>{t("empty")}</PublicEmptyState>
        ) : (
          <div className="mt-6 border-t border-border pt-6">
            <PublicMapGraph graph={graph} />
          </div>
        )}
      </main>
    </BlogPageShell>
  );
}
