import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import Link from "next/link";

import { BlogDirectoryGrid } from "@/components/home/BlogDirectory";
import { PlatformLayout } from "@/components/layout/PlatformLayout";
import { SiteHeader } from "@/components/SiteHeader";
import { SiteFooter } from "@/components/shell/SiteFooter";
import { FilterChip } from "@/components/ui/Pill";
import { languageName } from "@/lib/languages";
import { getPageLayout, getPublicBlogs } from "@/lib/server-api";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("BlogsPage");
  return { title: t("title"), alternates: { canonical: "/blogs" } };
}

const DIRECTORY_LOCALES = ["it", "en", "de", "fr"];

/** Public directory of indexable blogs (mockup 4c). Search and language filter
 * are passed to `GET /blogs`, sorted by activity. */
export default async function BlogsPage({ searchParams }: { searchParams: Promise<{ locale?: string; q?: string; layout_preview?: string }> }) {
  const { locale, q, layout_preview: preview } = await searchParams;
  const [blogs, t] = await Promise.all([
    getPublicBlogs({ limit: 100, q: q?.trim() || undefined, locale: locale || undefined, sort: "active" }).catch(() => []),
    getTranslations("BlogsPage"),
  ]);
  const href = (code: string) => {
    const params = new URLSearchParams();
    if (q) params.set("q", q);
    if (code) params.set("locale", code);
    const qs = params.toString();
    return qs ? `/blogs?${qs}` : "/blogs";
  };
  const body = (
    <div className="flex min-w-0 flex-col gap-7">
      <div className="flex flex-col gap-4 md:flex-row md:items-end md:justify-between">
        <div className="flex flex-col gap-1.5">
          <h1 className="font-serif text-3xl font-medium tracking-tight md:text-[40px]">{t("title")}</h1>
          <p className="text-muted md:text-base">{t("subtitle", { count: blogs.length })}</p>
        </div>
        <form className="flex items-center gap-2 rounded-[10px] border border-border bg-surface px-3.5 py-2 text-sm text-muted md:w-80">
          {locale && <input type="hidden" name="locale" value={locale} />}
          <span aria-hidden="true">⌕</span>
          <input
            name="q"
            defaultValue={q}
            placeholder={t("search")}
            aria-label={t("search")}
            className="w-full bg-transparent text-foreground outline-none placeholder:text-muted"
          />
        </form>
      </div>
      <div className="flex flex-wrap gap-2 border-b border-border pb-3">
        <Link href={href("")} className="no-underline">
          <FilterChip active={!locale}>{t("all")}</FilterChip>
        </Link>
        {DIRECTORY_LOCALES.map((code) => (
          <Link key={code} href={href(code)} className="no-underline">
            <FilterChip active={locale === code}>{languageName(code, code)}</FilterChip>
          </Link>
        ))}
      </div>
      <BlogDirectoryGrid blogs={blogs} />
    </div>
  );
  // visual builder: a saved layout of the page places this content with its `content` block
  const layout = await getPageLayout("blogs", null, preview);
  if (layout?.layout) {
    return (
      <>
        <SiteHeader />
        <PlatformLayout layout={layout.layout} snippets={layout.snippets} query={{ followingTab: false }} content={body} />
        <SiteFooter />
      </>
    );
  }
  return (
    <>
      <SiteHeader />
      <main className="mx-auto flex w-full max-w-[1184px] flex-1 flex-col gap-7 px-5 py-10 lg:px-12 lg:py-12">{body}</main>
      <SiteFooter />
    </>
  );
}
