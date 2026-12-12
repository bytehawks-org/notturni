import { getTranslations } from "next-intl/server";
import Link from "next/link";

import { FeedPostCard } from "@/components/FeedPostCard";
import { FollowingFeed } from "@/components/home/FollowingFeed";
import { FilterChip } from "@/components/ui/Pill";
import { languageName } from "@/lib/languages";
import type { Post } from "@/lib/types";

/** Pieces of the platform home, shared by the default home (`app/page.tsx`) and by the block
 * layout of the visual builder (`components/layout/PlatformLayout`). */

export interface PlatformFeedProps {
  posts: Post[];
  /** Title of the blogs by slug, for the cards. */
  blogTitles: Map<string, string>;
  feedLocales: { locale: string }[];
  tag?: string;
  category?: string;
  locale?: string;
  followingTab: boolean;
}

/** The feed: "Latest" and "Following" tabs, language chips, active filter, post cards. */
export async function PlatformFeed({ posts, blogTitles, feedLocales, tag, category, locale, followingTab }: PlatformFeedProps) {
  const t = await getTranslations("HomePage");
  const filtered = Boolean(tag || category);
  const localeHref = (code: string) => {
    const params = new URLSearchParams();
    if (tag) params.set("tag", tag);
    if (category) params.set("category", category);
    if (code) params.set("locale", code);
    const qs = params.toString();
    return qs ? `/?${qs}` : "/";
  };

  return (
    <>
      <div className="mt-2 flex flex-wrap items-center justify-between gap-3 border-b border-border pb-3">
        <div className="flex gap-6 text-sm text-muted">
          <Link
            href="/"
            className={`-mb-[13px] pb-3 no-underline ${followingTab ? "hover:text-foreground" : "border-b-2 border-primary font-semibold text-foreground"}`}
          >
            {t("latest")}
          </Link>
          <Link
            href="/?tab=following"
            className={`-mb-[13px] pb-3 no-underline ${followingTab ? "border-b-2 border-primary font-semibold text-foreground" : "hover:text-foreground"}`}
          >
            {t("following")}
          </Link>
        </div>
        <div className="flex flex-wrap gap-1.5">
          {feedLocales.length > 0 && (
            <>
              {feedLocales.map(({ locale: code }) => (
                <Link
                  key={code}
                  href={localeHref(code)}
                  className="no-underline"
                >
                  <FilterChip active={locale === code}>
                    {languageName(code, code)}
                  </FilterChip>
                </Link>
              ))}
              <Link href={localeHref("")} className="no-underline">
                <FilterChip active={!locale}>{t("allLanguages")}</FilterChip>
              </Link>
            </>
          )}
          <Link href="/feed.xml" className="ml-1 text-[13px] text-muted no-underline hover:text-foreground">
            {t("rssLink")}
          </Link>
        </div>
      </div>
      {followingTab ? (
        <FollowingFeed />
      ) : (
        <>
          {filtered && (
            <div className="flex items-center gap-2.5 text-sm text-muted">
              <span>
                {tag && (
                  <>
                    {t("taggedWith")}{" "}
                    <b className="font-semibold text-foreground">#{tag}</b>
                  </>
                )}
                {category && (
                  <>
                    {t("inCategory")}{" "}
                    <b className="font-semibold text-foreground">
                      {category}
                    </b>
                  </>
                )}
              </span>
              <Link
                href="/"
                className="text-[13px] no-underline hover:underline"
              >
                {t("removeFilter")}
              </Link>
            </div>
          )}
          {posts.length === 0 ? (
            <p className="py-10 text-center text-sm text-muted">
              {filtered ? t("noPosts") : t("nothingYet")}
            </p>
          ) : (
            <div className="flex flex-col">
              {posts.map((post) => (
                <FeedPostCard
                  key={post.id}
                  post={post}
                  blogTitle={blogTitles.get(post.blog_slug)}
                />
              ))}
            </div>
          )}
          {posts.length > 0 && (
            <span className="pt-2 text-center text-[13px] text-muted">
              {t("showing", { count: posts.length })}
            </span>
          )}
        </>
      )}
    </>
  );
}

/** "Start your blog" card (portability pillar, link to the registration). */
export async function StartCard() {
  const tHome = await getTranslations("Home");
  return (
    <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-[18px] py-4 text-[13px] leading-relaxed text-muted">
      <span className="font-serif text-[17px] text-foreground">
        {tHome("pillars.portability.title")}
      </span>
      <span>{tHome("pillars.portability.body")}</span>
      <Link
        href="/register"
        className="font-medium text-primary no-underline hover:underline"
      >
        {tHome("startBlog")} →
      </Link>
    </div>
  );
}
