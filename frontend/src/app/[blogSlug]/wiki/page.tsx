import type { Metadata, ResolvingMetadata } from "next";
import { spaceTitleOf, withSiteOpenGraph } from "@/lib/metadata";
import { getTranslations } from "next-intl/server";
import { notFound, redirect } from "next/navigation";

import { AccessGate } from "@/components/blog/AccessGate";
import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { PublicIndexHeader } from "@/components/blog/PublicIndexHeader";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { WikiIndex } from "@/components/space/WikiIndex";
import { AccessRequiredError } from "@/lib/access-required";
import { currentBlogLinks } from "@/lib/blog-links";
import { getPrimaryBlogSlug, getPublicBlog, getPublicBlogConfig, getPublicOutline, getPublicPublications, isModuleActive } from "@/lib/server-api";
import { spaceHref, spaceCanonical } from "@/lib/site";
import { hasIntegratedWiki } from "@/lib/space-mode";

interface PageParams {
  blogSlug: string;
}

export async function generateMetadata({ params }: { params: Promise<PageParams> }, parent: ResolvingMetadata): Promise<Metadata> {
  const { blogSlug } = await params;
  let loaded;
  try {
    loaded = await Promise.all([getPublicBlog(blogSlug, { gate: true }), getTranslations("BlogNav"), getPrimaryBlogSlug()]);
  } catch (e) {
    // gated content: nothing to describe, and nothing to index
    if (e instanceof AccessRequiredError) return { robots: { index: false, follow: false } };
    throw e;
  }
  const [blog, t, primary] = loaded;
  if (!blog) return { title: await spaceTitleOf({ page: t("wiki") }) };
  const title = await spaceTitleOf({ page: t("wiki"), title: blog.title, subtitle: blog.subtitle });
  const href = spaceHref(blogSlug, "/wiki", primary);
  return {
    title,
    alternates: { canonical: spaceCanonical(blog, href) },
    robots: blog.search_indexing_enabled ? undefined : { index: false, follow: false },
    openGraph: await withSiteOpenGraph(parent, { title, type: "website", url: spaceCanonical(blog, href) }),
  };
}

/** /{blog}/wiki: index of the integrated wiki of a blog (its wiki pages, as a tree). The articles stay on the
 * home. A wiki or docs Space has no such page: its home is already the index, so the page redirects there.
 * A blog without the integrated wiki: 404. A `members` blog and an anonymous visitor: the `AccessGate`
 * (members-only notice with sign-in and, where allowed, sign-up links), which loads the index for a signed-in reader. */
export default async function BlogWikiPage({ params }: { params: Promise<PageParams> }) {
  // the `wiki` module is off: the page does not exist
  if (!(await isModuleActive("wiki"))) notFound();
  const { blogSlug } = await params;
  let loaded;
  try {
    loaded = await Promise.all([
      getPublicBlog(blogSlug, { gate: true }),
      getPublicBlogConfig(blogSlug),
      getTranslations("SpacePage"),
      getTranslations("BlogNav"),
      currentBlogLinks(blogSlug),
    ]);
  } catch (e) {
    if (e instanceof AccessRequiredError) {
      return <AccessGate kind="wiki" blogSlug={blogSlug} basePath={(await currentBlogLinks(blogSlug)).basePath} />;
    }
    throw e;
  }
  const [blog, config, t, tNav, links] = loaded;
  if (!blog) notFound();
  if (blog.kind !== "blog") redirect(links.homeHref);
  if (!hasIntegratedWiki(blog)) notFound();
  const hasPublications = (await getPublicPublications(blogSlug).catch(() => [])).length > 0;
  const headerProps = {
    blogSlug,
    basePath: links.basePath,
    homeHref: links.homeHref,
    name: blog.title,
    hasMap: blog.public_map_enabled,
    hasWiki: true,
    hasBibliography: blog.public_bibliography_enabled,
    hasMedia: blog.public_media_enabled,
    hasLinks: blog.public_links_enabled,
    hasPublications,
    current: "wiki" as const,
  };
  if (blogIsOffline(blog)) {
    return (
      <BlogPageShell config={config}>
        <BlogHeader {...headerProps} />
        <BlogStateNotice blog={blog} />
      </BlogPageShell>
    );
  }
  const outline = await getPublicOutline(blogSlug, blog.default_locale).catch(() => []);
  return (
    <BlogPageShell config={config}>
      <BlogHeader {...headerProps} actions={<BlogHeaderActions slug={blogSlug} />} />
      <main className="mx-auto w-full max-w-[1000px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <PublicIndexHeader title={tNav("wiki")} description={t("wikiIntro", { blog: blog.title })} />
        <WikiIndex outline={outline} basePath={links.basePath} emptyLabel={t("noPages")} />
      </main>
    </BlogPageShell>
  );
}
