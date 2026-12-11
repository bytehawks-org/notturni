import type { Metadata } from "next";
import { getLocale, getTranslations } from "next-intl/server";
import Link from "next/link";

import { UserDirectoryGrid } from "@/components/home/UserDirectory";
import { PlatformLayout } from "@/components/layout/PlatformLayout";
import { SiteHeader } from "@/components/SiteHeader";
import { SiteFooter } from "@/components/shell/SiteFooter";
import { FilterChip } from "@/components/ui/Pill";
import { interestLabel } from "@/lib/interests";
import { isSolo } from "@/lib/site";
import { languageName } from "@/lib/languages";
import { getPageLayout, getPublicInterests, getPublicUsers } from "@/lib/server-api";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("UsersPage");
  return { title: t("title"), alternates: { canonical: "/users" } };
}

const DIRECTORY_LOCALES = ["it", "en", "de", "fr"];

/** Public user directory (CLAUDE.md #5, "user directory" so users can be searched and followed).
 * Same pattern as `/blogs`. `q` and `locale` are passed to `GET /api/v1/users`. The backend already excludes
 * users who opted out of the directory (`dashboard/profile`, Privacy section).
 * `interest` filters by canonical key (block "user interests"). It is also reached
 * from the clickable chips on the public profile. */
export default async function UsersPage({
  searchParams,
}: {
  searchParams: Promise<{ locale?: string; q?: string; interest?: string; layout_preview?: string }>;
}) {
  const { locale, q, interest: requestedInterest, layout_preview: preview } = await searchParams;
  // In solo mode interests are not exposed: the filter and the GET /interests call are disabled.
  const solo = isSolo();
  const interest = solo ? undefined : requestedInterest;
  const [users, allInterests, uiLocale, t] = await Promise.all([
    getPublicUsers({
      limit: 100,
      q: q?.trim() || undefined,
      locale: locale || undefined,
      interest: interest || undefined,
      sort: "new",
    }).catch(() => []),
    solo ? Promise.resolve([]) : getPublicInterests(),
    getLocale(),
    getTranslations("UsersPage"),
  ]);
  const href = (code: string) => {
    const params = new URLSearchParams();
    if (q) params.set("q", q);
    if (interest) params.set("interest", interest);
    if (code) params.set("locale", code);
    const qs = params.toString();
    return qs ? `/users?${qs}` : "/users";
  };
  const activeInterest = allInterests.find((i) => i.key === interest);
  const body = (
    <div className="flex min-w-0 flex-col gap-7">
      <div className="flex flex-col gap-4 md:flex-row md:items-end md:justify-between">
        <div className="flex flex-col gap-1.5">
          <h1 className="font-serif text-3xl font-medium tracking-tight md:text-[40px]">{t("title")}</h1>
          <p className="text-muted md:text-base">{t("subtitle", { count: users.length })}</p>
        </div>
        <form className="flex items-center gap-2 rounded-[10px] border border-border bg-surface px-3.5 py-2 text-sm text-muted md:w-80">
          {locale && <input type="hidden" name="locale" value={locale} />}
          {interest && <input type="hidden" name="interest" value={interest} />}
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
      {interest && (
        <div className="flex items-center gap-2.5 text-sm text-muted">
          <span>
            {t("filteredByInterest")}{" "}
            <b className="font-semibold text-foreground">{interestLabel(activeInterest, interest, uiLocale)}</b>
          </span>
          <Link href={href("")} className="text-[13px] no-underline hover:underline">
            {t("removeFilter")}
          </Link>
        </div>
      )}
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
      <UserDirectoryGrid users={users} interests={allInterests} locale={uiLocale} />
    </div>
  );
  // visual builder: a saved layout of the page places this content with its `content` block
  const layout = await getPageLayout("users", null, preview);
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
