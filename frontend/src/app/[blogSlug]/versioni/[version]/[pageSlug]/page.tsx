import type { Metadata } from "next";
import { getLocale, getTranslations } from "next-intl/server";
import Link from "next/link";
import { notFound } from "next/navigation";

import { AccessGate } from "@/components/blog/AccessGate";
import { BlogPageShell } from "@/components/blog/BlogPageShell";
import { BlogStateNotice, blogIsOffline } from "@/components/blog/BlogStateNotice";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { PostToc } from "@/components/blog/PostToc";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { SpaceNav } from "@/components/space/SpaceNav";
import { Breadcrumbs, PrevNext } from "@/components/space/SpacePageChrome";
import { VersionBanner, VersionSelect } from "@/components/space/VersionChrome";
import { AccessRequiredError } from "@/lib/access-required";
import { currentBlogLinks } from "@/lib/blog-links";
import { languageName } from "@/lib/languages";
import { renderPost } from "@/lib/markdown";
import { spaceTitleOf } from "@/lib/metadata";
import { ancestorsOf, neighbours } from "@/lib/outline-tree";
import { getPublicVersionOutline, getPublicVersionPage, getPublicVersions } from "@/lib/server-api";
import { effectiveDisplayMode } from "@/lib/space-mode";
import { loadSpacePage } from "@/lib/space-page";

interface PageParams {
  blogSlug: string;
  version: string;
  pageSlug: string;
}

type SearchParams = Promise<{ lang?: string }>;

export async function generateMetadata({ params, searchParams }: { params: Promise<PageParams>; searchParams: SearchParams }): Promise<Metadata> {
  const { blogSlug, version, pageSlug } = await params;
  const page = await getPublicVersionPage(blogSlug, version, pageSlug, (await searchParams).lang).catch(() => null);
  return {
    title: await spaceTitleOf({ page: page ? `${page.title} · ${page.version_label}` : version }),
    robots: { index: false, follow: true },
  };
}

/** /{space}/versioni/{version}/{page}: a page of a version of the documentation, read-only. Same layout as the
 * current pages (index, breadcrumbs, and in docs mode the table of contents and previous/next). `[[links]]`
 * stay inside the version. `?lang=` picks the translation when two languages share a slug. */
export default async function VersionPageView({ params, searchParams }: { params: Promise<PageParams>; searchParams: SearchParams }) {
  const { blogSlug, version, pageSlug } = await params;
  const { lang } = await searchParams;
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
  const page = await getPublicVersionPage(blogSlug, version, pageSlug, lang);
  if (!page) notFound();
  const [outline, versions, t, tSpace, tPost, uiLocale] = await Promise.all([
    getPublicVersionOutline(blogSlug, version, page.locale).then((o) => o ?? []),
    getPublicVersions(blogSlug),
    getTranslations("DocVersions"),
    getTranslations("SpacePage"),
    getTranslations("Post"),
    getLocale(),
  ]);
  const base = space.links.basePath;
  const versionBase = `${base}/versioni/${encodeURIComponent(version)}`;
  const hrefFor = (n: { slug: string }) => `${versionBase}/${n.slug}`;
  const { html, headings } = await renderPost(page.content, {
    wikiLinks: { hrefFor: (slug) => `${versionBase}/${slug}` },
    footnoteLabels: { title: tPost("notes"), backToText: tPost("backToText") },
    expandImageLabel: tPost("expandImage"),
    copyCodeLabel: tPost("copyCode"),
    copiedCodeLabel: tPost("copiedCode"),
  });
  const mode = effectiveDisplayMode(space.blog);
  const trail = ancestorsOf(outline, page.id);
  const { prev, next } = neighbours(outline, page.id);
  const sidebar = <SpaceNav nodes={outline} currentId={page.id} hrefFor={hrefFor} openPath={new Set(trail.map((n) => n.id))} />;

  return (
    <BlogPageShell config={space.config}>
      <BlogHeader {...space.header} actions={<BlogHeaderActions slug={blogSlug} />} />
      {blogIsOffline(space.blog) ? (
        <BlogStateNotice blog={space.blog} />
      ) : (
        <main className="mx-auto w-full max-w-[1280px] flex-1 px-5 py-8 lg:px-10 lg:py-12">
          <div
            className={`grid gap-8 lg:gap-12 ${
              mode === "docs" ? "lg:grid-cols-[250px_minmax(0,1fr)] xl:grid-cols-[250px_minmax(0,1fr)_220px]" : "lg:grid-cols-[250px_minmax(0,1fr)]"
            }`}
          >
            <aside className="lg:sticky lg:top-8 lg:max-h-[calc(100vh-4rem)] lg:self-start lg:overflow-y-auto">
              <VersionSelect
                versions={versions}
                current={version}
                currentHref={space.links.homeHref}
                hrefFor={(v) => `${base}/versioni/${encodeURIComponent(v)}`}
                labels={{ title: t("version"), latest: t("latest") }}
              />
              <details className="rounded-xl border border-border bg-surface px-4 py-3 text-sm lg:hidden">
                <summary className="cursor-pointer font-medium text-foreground">{tSpace("index")}</summary>
                <div className="mt-3">{sidebar}</div>
              </details>
              <div className="hidden lg:block">{sidebar}</div>
            </aside>

            <article className="min-w-0 max-w-[760px]">
              <VersionBanner text={t("banner", { version: page.version_label })} linkLabel={t("goToLatest")} href={space.links.homeHref} />
              <Breadcrumbs spaceName={`${space.blog.title} · ${page.version_label}`} spaceHref={versionBase} trail={trail} hrefFor={hrefFor} label={tSpace("breadcrumb")} />
              <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[42px]">{page.title}</h1>
              {page.translations.length > 1 && (
                <p className="mt-3 flex flex-wrap gap-x-2 text-sm text-muted">
                  {page.translations.map((tr, i) => (
                    <span key={tr.id}>
                      {i > 0 && <span className="mr-2">·</span>}
                      {tr.id === page.id ? (
                        <span className="font-medium text-foreground">{languageName(tr.locale, uiLocale)}</span>
                      ) : (
                        <Link href={`${versionBase}/${tr.slug}?lang=${tr.locale}`} className="no-underline hover:text-foreground">
                          {languageName(tr.locale, uiLocale)}
                        </Link>
                      )}
                    </span>
                  ))}
                </p>
              )}
              <div style={{ fontSize: "var(--blog-body-size)" }}>
                <div className="notturni-prose notturni-prose--reading mt-8 leading-[1.7]" dangerouslySetInnerHTML={{ __html: html }} />
              </div>
              {mode === "docs" && <PrevNext prev={prev} next={next} hrefFor={hrefFor} prevLabel={tSpace("previous")} nextLabel={tSpace("next")} />}
            </article>

            {mode === "docs" && (
              <aside className="hidden xl:block">
                <div className="sticky top-8">
                  <span className="mb-2 block font-mono text-[11px] uppercase tracking-[.08em] text-muted">{tSpace("onThisPage")}</span>
                  <PostToc headings={headings} />
                </div>
              </aside>
            )}
          </div>
        </main>
      )}
    </BlogPageShell>
  );
}
