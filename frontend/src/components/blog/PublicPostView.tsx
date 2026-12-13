import type { CSSProperties } from "react";

import type { Metadata, ResolvingMetadata } from "next";
import { spaceIcons, spaceTitleOf, withSiteOpenGraph } from "@/lib/metadata";
import { getLocale, getTranslations } from "next-intl/server";
import Image from "next/image";
import Link from "next/link";
import { notFound } from "next/navigation";

import { BlogPageShell, blogMeasure } from "@/components/blog/BlogPageShell";
import { JsonLd } from "@/components/blog/JsonLd";
import { PostActions } from "@/components/blog/PostActions";
import { PostCustomFields } from "@/components/blog/PostCustomFields";
import { BlogHeaderActions } from "@/components/blog/PostHeaderActions";
import { PostToc } from "@/components/blog/PostToc";
import { SensitiveImage } from "@/components/blog/SensitiveImage";
import { ChapterNav, ChapterProgress } from "@/components/publications/PublicationIndex";
import { ReadBeacon } from "@/components/blog/ReadBeacon";
import { ReportButton } from "@/components/blog/ReportDialog";
import { CommentsSection } from "@/components/CommentsSection";
import { FragmentReader } from "@/components/FragmentReader";
import { LightboxMetadata } from "@/components/Lightbox";
import { BlogHeader } from "@/components/shell/BlogHeader";
import { TagPills } from "@/components/TagPills";
import { formatDate, readingMinutes } from "@/lib/format";
import { languageName } from "@/lib/languages";
import { AccessGate } from "@/components/blog/AccessGate";
import { PasswordGate } from "@/components/blog/PasswordGate";
import { AccessRequiredError } from "@/lib/access-required";
import { renderPost } from "@/lib/markdown";
import { displayPostStatus } from "@/lib/post-status";
import type { Post } from "@/lib/types";
import { postSummary } from "@/lib/feed";
import { getPostPreview, getPrimaryBlogSlug, getPublicBacklinks, getPublicBlog, getPublicOutline, getPublicBlogConfig, getPublicPostByPermalink, getPublicPostTranslations, getPublicPublication, getPublicPublications, getPublicVersions } from "@/lib/server-api";
import { siteUrl, spaceCanonical, spaceHref } from "@/lib/site";
import { blogLinks } from "@/lib/blog-path";
import { ancestorsOf, neighbours } from "@/lib/outline-tree";
import { effectiveDisplayMode, hasIntegratedWiki, isWikiPage } from "@/lib/space-mode";
import { SpaceNav } from "@/components/space/SpaceNav";
import { Breadcrumbs, PrevNext } from "@/components/space/SpacePageChrome";
import { VersionSelect } from "@/components/space/VersionChrome";

export interface PageParams {
  blogSlug: string;
  postSlug: string;
}

/** Metadata of a post. `root`: a post of the primary blog served at `/post/{slug}` only. The Space segment
 * template does not exist there, so the absolute title and the Space favicon are set here. */
export async function generatePostMetadata(
  { params }: { params: Promise<PageParams> },
  parent: ResolvingMetadata,
  { root = false }: { root?: boolean } = {},
): Promise<Metadata> {
  const { blogSlug, postSlug } = await params;
  let post, blog;
  try {
    [post, blog] = await Promise.all([getPublicPostByPermalink(blogSlug, postSlug, { gate: true }), getPublicBlog(blogSlug, { gate: true })]);
  } catch (e) {
    // gated content: nothing to describe, and nothing to index
    if (e instanceof AccessRequiredError) return { robots: { index: false, follow: false } };
    throw e;
  }
  if (!post) return {};
  const description = postSummary(post);
  return {
    title: await spaceTitleOf(blog ? { page: post.title, title: blog.title, subtitle: blog.subtitle } : { page: post.title }),
    ...(root ? { icons: spaceIcons(blog?.favicon_url) } : {}),
    description,
    alternates: { canonical: spaceCanonical(blog, post.permalink) },
    // Per-crawler opt-out (app/domain/seo.py::effective_search_indexing).
    // Blocking specific AI/LLM crawlers goes through robots.txt
    // (frontend/src/app/robots.ts), not through this meta tag.
    robots: post.effective_search_indexing_enabled ? undefined : { index: false, follow: false },
    // Without an own cover (or if the cover is sensitive), the portal share image applies
    openGraph: await withSiteOpenGraph(parent, {
      title: post.title,
      description,
      type: "article",
      url: spaceCanonical(blog, post.permalink),
      publishedTime: post.published_at ?? undefined,
      authors: [post.author_display_name],
      images: post.cover_image_url && !post.cover_image_is_sensitive ? [post.cover_image_url] : undefined,
    }),
  };
}

/**
 * Optional post subtitle, shown under the title. It is a deck, not a section heading,
 * so it is a `<p>`. Plain text: React escapes it, it is never parsed as HTML or Markdown.
 * Renders nothing when `text` is null or empty.
 */
export function PostSubtitle({ text, className = "mt-2" }: { text: string | null | undefined; className?: string }) {
  if (!text) return null;
  return (
    <p className={`${className} font-serif text-[24px] italic leading-snug text-muted md:text-[30px]`}>{text}</p>
  );
}

/** Bar on top of a preview (`/anteprima/{token}`): the status of the post and a reminder that readers do not
 * see it yet. Sticky, so it stays visible while scrolling a long post. */
export async function PreviewBanner({ post }: { post: Pick<Post, "status" | "published_at"> }) {
  const [t, tStatus] = await Promise.all([getTranslations("PostPreview"), getTranslations("Status")]);
  const status = displayPostStatus(post);
  return (
    <div role="status" className="sticky top-0 z-40 border-b border-warn/40 bg-warn/15 px-4 py-2 text-center text-sm text-foreground">
      <strong className="font-semibold">{t("title")}</strong> · {tStatus(status)} · {status === "published" ? t("published") : t("notPublic")}
    </div>
  );
}

/** Public post page (mockup 1a desktop / 1b mobile). From xl, the grid is
 * `1fr 680px 1fr`, with the index on the left and notes, category and languages on the
 * right. Below xl, it is a single column, and the fragment menu is a bottom sheet. */
export async function PublicPostView({ params, previewToken }: { params: Promise<PageParams>; previewToken?: string }) {
  // preview of a post not published yet (`/anteprima/{token}`): the post comes from the token, the Space from it
  const previewPost = previewToken ? await getPostPreview(previewToken) : undefined;
  if (previewPost === null) notFound();
  const preview = previewPost !== undefined;
  const { blogSlug, postSlug } = previewPost ? { blogSlug: previewPost.blog_slug, postSlug: previewPost.slug } : await params;
  const primarySlug = await getPrimaryBlogSlug();
  let loaded;
  try {
    loaded = await Promise.all([
      previewPost ?? getPublicPostByPermalink(blogSlug, postSlug, { gate: true }),
      // a members-only Space gives no public data to the preview: the post shows without the Space name
      getPublicBlog(blogSlug, { gate: !preview }),
      getPublicBlogConfig(blogSlug),
      getTranslations("PostPage"),
      getLocale(),
      blogLinks(blogSlug, primarySlug),
    ]);
  } catch (e) {
    // members blog, anonymous caller: the server sends no content; the client gate loads it for a signed-in reader
    if (e instanceof AccessRequiredError) {
      return <AccessGate kind="post" blogSlug={blogSlug} postSlug={postSlug} basePath={(await blogLinks(blogSlug, primarySlug)).basePath} />;
    }
    throw e;
  }
  const [post, blog, config, t, locale, links] = loaded;
  const basePath = links.basePath;
  if (!post) notFound();
  const measure = blogMeasure(config);
  const articleWidth = measure === "narrow" ? "560px" : "680px";
  const tPost = await getTranslations("Post");
  const translations = (await getPublicPostTranslations(post.id).catch(() => [])).filter(
    (tr) => tr.status === "published"
  );
  // B9: chapter of a publication. Shows a progress bar and prev/next links.
  const [publication, publications] = await Promise.all([
    post.publication ? getPublicPublication(blogSlug, post.publication.name).catch(() => null) : Promise.resolve(null),
    getPublicPublications(blogSlug).catch(() => []),
  ]);
  const chapterIndex = publication ? publication.chapters.findIndex((c) => c.post_id === post.id) : -1;
  const chapter = chapterIndex >= 0 && publication ? { current: chapterIndex + 1, total: publication.chapters.length, prev: publication.chapters[chapterIndex - 1], next: publication.chapters[chapterIndex + 1] } : null;

  // wiki page: every post of a wiki/docs Space, and the pages of a blog's integrated wiki
  const isWikiSpace = isWikiPage(blog, post);
  // `[[links]]` resolve wherever the Space has wiki pages, so an article can cite them too
  const spaceHasWiki = isWikiSpace || hasIntegratedWiki(blog);
  const backlinks = isWikiSpace ? await getPublicBacklinks(post.id).catch(() => []) : [];
  const { html, headings } = await renderPost(post.content, {
    mentions: post.mentions_enabled,
    wikiLinks: spaceHasWiki ? { hrefFor: (slug) => `${basePath}/${slug}` } : undefined,
    tags: post.tags,
    notes: post.notes,
    footnoteLabels: { title: tPost("notes"), backToText: tPost("backToText") },
    expandImageLabel: tPost("expandImage"),
    copyCodeLabel: tPost("copyCode"),
    copiedCodeLabel: tPost("copiedCode"),
    snippets: post.snippets,
  });
  const blogTitle = blog?.title ?? blogSlug;
  const minutes = readingMinutes(post.content);
  const publishedDate = post.published_at ? formatDate(post.published_at, locale) : null;
  const citation = `${post.author_display_name}, “${post.title}”, ${blogTitle}${publishedDate ? `, ${publishedDate}.` : "."}`;

  // Schema.org structured data: `dateModified` is omitted.
  // The model does not track it separately from `created_at`/`published_at`
  // (the post has no "last modified" field). The field stays absent
  // instead of reporting an unreliable value.
  const jsonLd = {
    "@context": "https://schema.org",
    "@type": "BlogPosting",
    headline: post.title,
    description: postSummary(post),
    url: `${siteUrl()}${post.permalink}`,
    mainEntityOfPage: `${siteUrl()}${post.permalink}`,
    datePublished: post.published_at ?? undefined,
    inLanguage: post.locale,
    author: { "@type": "Person", name: post.author_display_name },
    isPartOf: { "@type": "Blog", name: blogTitle, url: `${siteUrl()}${spaceHref(blogSlug, "", primarySlug)}` },
    ...(post.cover_image_url && !post.cover_image_is_sensitive ? { image: post.cover_image_url } : {}),
  };

  const rail = (
    <div className="flex flex-col gap-6 text-[13px]">
      {/* The full notes list is already at the foot of the body (renderFootnotes). This is only the link. */}
      {(post.notes?.length ?? 0) > 0 && (
        <Link href={`${basePath}/bibliografia`} className="text-primary no-underline hover:underline">
          {tPost("blogBibliography")}
        </Link>
      )}
      {backlinks.length > 0 && (
        <div className="flex flex-col gap-2">
          <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{tPost("backlinks")}</span>
          <ul className="flex flex-col gap-1">
            {backlinks.map((b) => (
              <li key={b.id}>
                <Link href={`${basePath}/${b.slug}`} className="text-primary no-underline hover:underline">
                  {b.title}
                </Link>
              </li>
            ))}
          </ul>
        </div>
      )}
      {(post.category || translations.length > 1) && (
        <div className="flex flex-col gap-2">
          <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("about")}</span>
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-muted">
            {post.category && (
              <Link href={`/?category=${encodeURIComponent(post.category.slug)}`} className="font-medium text-foreground no-underline hover:text-primary">
                {post.category.name}
              </Link>
            )}
            {post.category && translations.length > 1 && <span>·</span>}
            {translations.map((tr, i) => (
              <span key={tr.id}>
                {i > 0 && <span className="mr-2">·</span>}
                {tr.locale === post.locale ? (
                  <span className="font-medium text-foreground">{languageName(tr.locale, locale)}</span>
                ) : (
                  <Link href={`${basePath}/${tr.slug}`} className="no-underline hover:text-foreground">
                    {languageName(tr.locale, locale)}
                  </Link>
                )}
              </span>
            ))}
          </div>
        </div>
      )}
    </div>
  );

  // Wiki and docs Spaces: a sidebar with the index and breadcrumbs. In docs mode, also an index
  // on the right and previous/next page links. These layouts replace the blog article layout.
  if (blog && isWikiSpace) {
    const mode = effectiveDisplayMode(blog);
    const tSpace = await getTranslations("SpacePage");
    const [outline, versions, tVersions] = await Promise.all([
      getPublicOutline(blogSlug, post.locale).catch(() => []),
      blog.kind !== "blog" ? getPublicVersions(blogSlug) : Promise.resolve([]),
      getTranslations("DocVersions"),
    ]);
    const hrefFor = (n: { slug: string }) => `${basePath}/${n.slug}`;
    const trail = ancestorsOf(outline, post.id);
    const { prev, next } = neighbours(outline, post.id);
    const sidebar = (
      <SpaceNav nodes={outline} currentId={post.id} hrefFor={hrefFor} openPath={new Set(trail.map((n) => n.id))} />
    );
    return (
      <BlogPageShell config={config}>
        {!preview && <JsonLd data={jsonLd} />}
        {preview && <PreviewBanner post={previewPost} />}
        <LightboxMetadata items={post.image_metadata} />
        <BlogHeader blogSlug={blogSlug} basePath={basePath} homeHref={links.homeHref} name={blogTitle} hasMap={blog?.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog?.public_bibliography_enabled} hasMedia={blog?.public_media_enabled} hasLinks={blog?.public_links_enabled} current={hasIntegratedWiki(blog) ? "wiki" : "posts"} hasPublications={publications.length > 0} actions={<BlogHeaderActions slug={blogSlug} />} />
        <main className="mx-auto w-full max-w-[1280px] flex-1 px-5 py-8 lg:px-10 lg:py-12">
          <div
            className={`grid gap-8 lg:gap-12 ${
              mode === "docs" ? "lg:grid-cols-[250px_minmax(0,1fr)] xl:grid-cols-[250px_minmax(0,1fr)_220px]" : "lg:grid-cols-[250px_minmax(0,1fr)]"
            }`}
          >
            <aside className="lg:sticky lg:top-8 lg:max-h-[calc(100vh-4rem)] lg:self-start lg:overflow-y-auto">
              <VersionSelect
                versions={versions}
                current={null}
                currentHref={links.homeHref}
                hrefFor={(v) => `${basePath}/versioni/${encodeURIComponent(v)}`}
                labels={{ title: tVersions("version"), latest: tVersions("latest") }}
              />
              <details className="rounded-xl border border-border bg-surface px-4 py-3 text-sm lg:hidden">
                <summary className="cursor-pointer font-medium text-foreground">{tSpace("index")}</summary>
                <div className="mt-3">{sidebar}</div>
              </details>
              <div className="hidden lg:block">{sidebar}</div>
            </aside>

            <article className="min-w-0 max-w-[760px]">
              <Breadcrumbs
                spaceName={hasIntegratedWiki(blog) ? `${blogTitle} · Wiki` : blogTitle}
                spaceHref={hasIntegratedWiki(blog) ? `${basePath}/wiki` : basePath || "/"}
                trail={trail}
                hrefFor={hrefFor}
                label={tSpace("breadcrumb")}
              />
              <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[42px]">
                {post.title}
              </h1>
              <PostSubtitle text={post.subtitle} />
              <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-muted">
                <span>{post.author_display_name}</span>
                <span>{t("minRead", { min: minutes })}</span>
                {!preview && <PostActions permalink={links.fromPermalink(post.permalink)} title={post.title} citation={citation} />}
                {!preview && <ReportButton target={{ type: "post", id: post.id }} />}
                {blog.public_history_enabled && (
                  <Link href={`${basePath}/cronologia/${post.slug}`} className="no-underline hover:text-foreground">
                    {tSpace("history")}
                  </Link>
                )}
              </div>
              {translations.length > 1 && (
                <p className="mt-2 flex flex-wrap gap-x-2 text-sm text-muted">
                  {translations.map((tr, i) => (
                    <span key={tr.id}>
                      {i > 0 && <span className="mr-2">·</span>}
                      {tr.locale === post.locale ? (
                        <span className="font-medium text-foreground">{languageName(tr.locale, locale)}</span>
                      ) : (
                        <Link href={`${basePath}/${tr.slug}`} className="no-underline hover:text-foreground">
                          {languageName(tr.locale, locale)}
                        </Link>
                      )}
                    </span>
                  ))}
                </p>
              )}
              {mode === "docs" && headings.length > 0 && (
                <details className="mt-6 rounded-xl border border-border bg-surface px-4 py-3 text-sm xl:hidden">
                  <summary className="cursor-pointer font-medium text-foreground">{t("inThisPost")}</summary>
                  <div className="mt-3">
                    <PostToc headings={headings} />
                  </div>
                </details>
              )}
              <div style={{ fontSize: "var(--blog-body-size)" }}>
                {post.locked ? (
                  <PasswordGate postId={post.id} blogSlug={blogSlug} postSlug={post.slug} />
                ) : (
                  <FragmentReader
                    postId={post.id}
                    html={html}
                    permalink={links.fromPermalink(post.permalink)}
                    quoteAttribution={`${post.author_display_name}, ${post.title}`}
                    className="notturni-prose notturni-prose--reading mt-8 leading-[1.7]"
                  />
                )}
              </div>
              {post.custom_fields && post.custom_fields.length > 0 && (
                <div className="mt-10">
                  <PostCustomFields fields={post.custom_fields} />
                </div>
              )}
              {post.tags.length > 0 && (
                <div className="mt-10">
                  <TagPills tags={post.tags} />
                </div>
              )}
              {backlinks.length > 0 && (
                <section className="mt-10 rounded-xl border border-border bg-surface px-5 py-4">
                  <h2 className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{tPost("backlinks")}</h2>
                  <ul className="mt-2 flex flex-col gap-1 text-[15px]">
                    {backlinks.map((b) => (
                      <li key={b.id}>
                        <Link href={`${basePath}/${b.slug}`} className="text-primary no-underline hover:underline">
                          {b.title}
                        </Link>
                      </li>
                    ))}
                  </ul>
                </section>
              )}
              {mode === "docs" && (
                <PrevNext prev={prev} next={next} hrefFor={hrefFor} prevLabel={tSpace("previous")} nextLabel={tSpace("next")} />
              )}
              {!preview && post.effective_comments_mode && !post.locked && <CommentsSection postId={post.id} mode={post.effective_comments_mode} />}
              {!preview && <ReadBeacon postId={post.id} />}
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
      </BlogPageShell>
    );
  }

  return (
    <BlogPageShell config={config}>
      {!preview && <JsonLd data={jsonLd} />}
      {preview && <PreviewBanner post={previewPost} />}
      <LightboxMetadata items={post.image_metadata} />
      <BlogHeader blogSlug={blogSlug} basePath={basePath} homeHref={links.homeHref} name={blogTitle} hasMap={blog?.public_map_enabled} hasWiki={hasIntegratedWiki(blog)} hasBibliography={blog?.public_bibliography_enabled} hasMedia={blog?.public_media_enabled} hasLinks={blog?.public_links_enabled} current={chapter ? "publications" : "posts"} hasPublications={publications.length > 0} actions={<BlogHeaderActions slug={blogSlug} />} />
      {chapter && <ChapterProgress current={chapter.current} total={chapter.total} />}
      <main className="mx-auto w-full max-w-[1184px] flex-1 px-5 py-10 lg:px-12 lg:py-14">
        <div
          className="grid gap-10 xl:grid-cols-[minmax(0,1fr)_var(--blog-article-width)_minmax(0,1fr)] xl:gap-12"
          style={{ "--blog-article-width": articleWidth } as CSSProperties}
        >
          <aside className="hidden xl:block">
            <div className="sticky top-8">
              <PostToc headings={headings} />
            </div>
          </aside>

          <article className="mx-auto w-full min-w-0" style={{ maxWidth: articleWidth }}>
            <header className="flex flex-col gap-4">
              {chapter && publication && (
                <Link href={`${basePath}/pub/${publication.name}`} className="font-mono text-[11px] uppercase tracking-[.08em] text-primary no-underline hover:underline">
                  {publication.title} · {chapter.current}/{chapter.total}
                </Link>
              )}
              <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[44px]">
                {post.title}
              </h1>
              {/* Chapter header is a flex column with gap-4: pull the subtitle up to the title. */}
              <PostSubtitle text={post.subtitle} className="-mt-2" />
              <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-muted">
                <span className="flex items-center gap-2">
                  {post.author_avatar_url ? (
                    <Image
                      src={post.author_avatar_url}
                      alt=""
                      width={28}
                      height={28}
                      className="h-7 w-7 rounded-full object-cover"
                      unoptimized
                    />
                  ) : (
                    <span className="grid h-7 w-7 place-items-center rounded-full bg-primary font-serif text-sm text-background">
                      {post.author_display_name[0]?.toUpperCase()}
                    </span>
                  )}
                  <span className="font-medium text-foreground">{post.author_display_name}</span>
                </span>
                {publishedDate && <span>{publishedDate}</span>}
                <span>{t("minRead", { min: minutes })}</span>
                {post.category && (
                  <Link href={`/?category=${encodeURIComponent(post.category.slug)}`} className="no-underline hover:text-foreground">
                    {post.category.name}
                  </Link>
                )}
              </div>
              <div className="flex flex-wrap items-center gap-4">
                {!preview && <PostActions permalink={links.fromPermalink(post.permalink)} title={post.title} citation={citation} />}
                {!preview && <ReportButton target={{ type: "post", id: post.id }} />}
              </div>
            </header>

            {post.cover_image_url && (
              <SensitiveImage
                src={post.cover_image_url}
                alt={post.cover_image_alt_text || post.image_metadata?.[post.cover_image_url]?.alt_text}
                sensitive={post.cover_image_is_sensitive}
                priority
                sizes="(min-width: 768px) 680px, 100vw"
                className="mt-8 block aspect-[16/9] w-full overflow-hidden rounded-xl object-cover"
                revealLabel={t("revealCover")}
                sensitiveLabel={t("sensitiveCover")}
                expandLabel={t("expandImage")}
              />
            )}

            {headings.length > 0 && (
              <div className="mt-6 xl:hidden">
                <details className="rounded-xl border border-border bg-surface px-4 py-3 text-sm">
                  <summary className="cursor-pointer font-medium text-foreground">{t("inThisPost")}</summary>
                  <div className="mt-3">
                    <PostToc headings={headings} />
                  </div>
                </details>
              </div>
            )}

            <div style={{ fontSize: "var(--blog-body-size)" }}>
              {post.locked ? (
                <PasswordGate postId={post.id} blogSlug={blogSlug} postSlug={post.slug} />
              ) : (
                <FragmentReader
                  postId={post.id}
                  html={html}
                  permalink={links.fromPermalink(post.permalink)}
                  quoteAttribution={`${post.author_display_name}, ${post.title}`}
                  className="notturni-prose notturni-prose--reading mt-8 leading-[1.7]"
                />
              )}
            </div>

            {post.custom_fields && post.custom_fields.length > 0 && (
              <div className="mt-10">
                <PostCustomFields fields={post.custom_fields} />
              </div>
            )}

            {post.tags.length > 0 && (
              <div className="mt-10">
                <TagPills tags={post.tags} />
              </div>
            )}

            <div className="mt-10 xl:hidden">{rail}</div>

            {chapter && publication && (
              <ChapterNav prev={chapter.prev} next={chapter.next} index={{ title: publication.title, href: `${basePath}/pub/${publication.name}` }} resolvePermalink={links.fromPermalink} />
            )}

            {!preview && post.effective_comments_mode && !post.locked && <CommentsSection postId={post.id} mode={post.effective_comments_mode} />}
            {!preview && <ReadBeacon postId={post.id} />}

            <p className="mt-10 text-[13px] leading-relaxed text-muted">{t("privacyNote")}</p>
          </article>

          <aside className="hidden xl:block">
            <div className="sticky top-8">{rail}</div>
          </aside>
        </div>
      </main>
    </BlogPageShell>
  );
}
