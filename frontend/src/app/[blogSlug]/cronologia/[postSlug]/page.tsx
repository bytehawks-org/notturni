import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { notFound } from "next/navigation";

import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { PublicHistory } from "@/components/space/PublicHistory";
import { AccessRequiredError } from "@/lib/access-required";
import { currentBlogLinks } from "@/lib/blog-links";
import { spaceTitleOf } from "@/lib/metadata";
import { getPublicBlog, getPublicBlogConfig } from "@/lib/server-api";
import { hasIntegratedWiki } from "@/lib/space-mode";

interface PageParams {
  blogSlug: string;
  postSlug: string;
}

/** History pages are never indexed: they repeat old versions of the text. */
export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("PublicHistory");
  return { title: await spaceTitleOf({ page: t("eyebrow") }), robots: { index: false, follow: false } };
}

/** /{space}/cronologia/{page}: revision history of a published wiki page, for its readers. Exists only if the owner
 * turned on the public history (`public_history_enabled`). In a members-only Space the server sees nothing: the
 * client component asks with the token of the signed-in reader, and the backend decides. */
export default async function PublicHistoryPage({ params }: { params: Promise<PageParams> }) {
  const { blogSlug, postSlug } = await params;
  const links = await currentBlogLinks(blogSlug);
  const pageHref = `${links.basePath}/${postSlug}`;
  let blog;
  try {
    blog = await getPublicBlog(blogSlug, { gate: true });
  } catch (e) {
    if (!(e instanceof AccessRequiredError)) throw e;
    return (
      <main className="mx-auto w-full max-w-[860px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <PublicHistory blogSlug={blogSlug} postSlug={postSlug} pageHref={pageHref} />
      </main>
    );
  }
  if (!blog || !blog.public_history_enabled || !blog.wiki_enabled) notFound();
  const config = await getPublicBlogConfig(blogSlug);
  const header = (
    <BlogHeader
      blogSlug={blogSlug}
      basePath={links.basePath}
      homeHref={links.homeHref}
      name={blog.title}
      hasMap={blog.public_map_enabled}
      hasWiki={hasIntegratedWiki(blog)}
      hasBibliography={blog.public_bibliography_enabled}
      hasMedia={blog.public_media_enabled}
      hasLinks={blog.public_links_enabled}
      current={hasIntegratedWiki(blog) ? "wiki" : "posts"}
      actions={<BlogHeaderActions slug={blogSlug} />}
    />
  );
  return (
    <BlogPageShell config={config}>
      {header}
      {blogIsOffline(blog) ? (
        <BlogStateNotice blog={blog} />
      ) : (
        <main className="mx-auto w-full max-w-[860px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
          <PublicHistory blogSlug={blogSlug} postSlug={postSlug} pageHref={pageHref} />
        </main>
      )}
    </BlogPageShell>
  );
}
