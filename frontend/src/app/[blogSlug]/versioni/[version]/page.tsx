import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { notFound } from "next/navigation";

import { AccessGate } from "@/components/blog/AccessGate";
import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { PublicIndexHeader } from "@/components/blog/PublicIndexHeader";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { VersionBanner, VersionSelect } from "@/components/space/VersionChrome";
import { WikiIndex } from "@/components/space/WikiIndex";
import { AccessRequiredError } from "@/lib/access-required";
import { currentBlogLinks } from "@/lib/blog-links";
import { spaceTitleOf } from "@/lib/metadata";
import { getPublicVersionOutline, getPublicVersions } from "@/lib/server-api";
import { loadSpacePage } from "@/lib/space-page";

interface PageParams {
  blogSlug: string;
  version: string;
}

export async function generateMetadata({ params }: { params: Promise<PageParams> }): Promise<Metadata> {
  const { version } = await params;
  // old versions are not indexed: the current pages are the reference for search engines
  return { title: await spaceTitleOf({ page: version }), robots: { index: false, follow: true } };
}

/** /{space}/versioni/{version}: index of a version of the documentation (read-only snapshot). */
export default async function VersionIndexPage({ params }: { params: Promise<PageParams> }) {
  const { blogSlug, version } = await params;
  let space;
  try {
    space = await loadSpacePage(blogSlug);
  } catch (e) {
    if (e instanceof AccessRequiredError) {
      return <AccessGate kind="wiki" blogSlug={blogSlug} basePath={(await currentBlogLinks(blogSlug)).basePath} />;
    }
    throw e;
  }
  if (!space || space.blog.kind === "blog") notFound();
  const [outline, versions, t, tSpace] = await Promise.all([
    getPublicVersionOutline(blogSlug, version, space.blog.default_locale),
    getPublicVersions(blogSlug),
    getTranslations("DocVersions"),
    getTranslations("SpacePage"),
  ]);
  if (!outline) notFound();
  const base = space.links.basePath;
  const label = versions.find((v) => v.slug === version)?.label ?? version;
  return (
    <BlogPageShell config={space.config}>
      <BlogHeader {...space.header} actions={<BlogHeaderActions slug={blogSlug} />} />
      {blogIsOffline(space.blog) ? (
        <BlogStateNotice blog={space.blog} />
      ) : (
        <main className="mx-auto w-full max-w-[1000px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
          <VersionSelect
            versions={versions}
            current={version}
            currentHref={space.links.homeHref}
            hrefFor={(v) => `${base}/versioni/${encodeURIComponent(v)}`}
            labels={{ title: t("version"), latest: t("latest") }}
          />
          <VersionBanner text={t("banner", { version: label })} linkLabel={t("goToLatest")} href={space.links.homeHref} />
          <PublicIndexHeader title={`${space.blog.title} · ${label}`} description={t("readOnly")} />
          <WikiIndex outline={outline} basePath={`${base}/versioni/${encodeURIComponent(version)}`} emptyLabel={tSpace("noPages")} />
        </main>
      )}
    </BlogPageShell>
  );
}
