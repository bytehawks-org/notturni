import type { Metadata } from "next";
import { getLocale, getTranslations } from "next-intl/server";
import Link from "next/link";
import { notFound } from "next/navigation";

import { AccessGate } from "@/components/blog/AccessGate";
import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { PublicIndexHeader } from "@/components/blog/PublicIndexHeader";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { AccessRequiredError } from "@/lib/access-required";
import { currentBlogLinks } from "@/lib/blog-links";
import { formatDate } from "@/lib/format";
import { spaceTitleOf } from "@/lib/metadata";
import { getPublicVersions } from "@/lib/server-api";
import { loadSpacePage } from "@/lib/space-page";

interface PageParams {
  blogSlug: string;
}

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("DocVersions");
  return { title: await spaceTitleOf({ page: t("title") }) };
}

/** /{space}/versioni: the versions of the documentation of a wiki/docs Space. */
export default async function VersionsPage({ params }: { params: Promise<PageParams> }) {
  const { blogSlug } = await params;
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
  const [versions, t, locale] = await Promise.all([getPublicVersions(blogSlug), getTranslations("DocVersions"), getLocale()]);
  const base = space.links.basePath;
  return (
    <BlogPageShell config={space.config}>
      <BlogHeader {...space.header} actions={<BlogHeaderActions slug={blogSlug} />} />
      {blogIsOffline(space.blog) ? (
        <BlogStateNotice blog={space.blog} />
      ) : (
        <main className="mx-auto w-full max-w-[860px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
          <PublicIndexHeader title={t("title")} description={t("intro", { space: space.blog.title })} />
          <ul className="mt-8 flex flex-col divide-y divide-border rounded-xl border border-border bg-surface">
            <li className="px-5 py-3">
              <Link href={space.links.homeHref} className="font-medium text-primary no-underline hover:underline">
                {t("latest")}
              </Link>
            </li>
            {versions.map((v) => (
              <li key={v.slug} className="flex flex-wrap items-baseline justify-between gap-2 px-5 py-3">
                <Link href={`${base}/versioni/${encodeURIComponent(v.slug)}`} className="font-medium text-primary no-underline hover:underline">
                  {v.label}
                  <span className="ml-2 font-mono text-xs text-muted">{v.slug}</span>
                </Link>
                <span className="text-xs text-muted">
                  {formatDate(v.created_at, locale)} · {t("pages", { count: v.pages })}
                </span>
              </li>
            ))}
          </ul>
        </main>
      )}
    </BlogPageShell>
  );
}
