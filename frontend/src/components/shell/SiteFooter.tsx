import Link from "next/link";
import { getLocale, getTranslations } from "next-intl/server";

import { renderSimpleMarkdown } from "@/lib/markdown";
import { getPlatformFooter, getPublicLegalLinks } from "@/lib/server-api";
import type { BlogConfig } from "@/lib/types";

interface SiteFooterProps {
  /** Present only when the footer appears inside a blog. Columns 1 and 2
   * can be overridden by `blogConfig.footer`. Column 3 and the bottom bar cannot.
   * They are always platform-only. See `crates/noct-blogs/src/rules.rs`. */
  blogConfig?: BlogConfig | null;
}

/** Footer shown on every public page, both platform and blog pages (explicit request).
 * It has 3 columns of free Markdown (images and links included) plus a bottom bar that is
 * always platform-only. It is an async Server Component, so a Client Component cannot import it
 * (see `app/u/[username]/layout.tsx`, which renders it in place of the page). It is absent
 * wherever nothing is configured, instead of showing an empty footer. */
export async function SiteFooter({ blogConfig }: SiteFooterProps = {}) {
  const locale = await getLocale();
  const [footer, legalLinks, t] = await Promise.all([getPlatformFooter(), getPublicLegalLinks(locale), getTranslations("Footer")]);
  const override = blogConfig?.footer;
  const columns = [override?.column1 || footer.column1, override?.column2 || footer.column2, footer.column3];
  const hasColumns = columns.some((c) => c && c.trim());
  const bottomBar = footer.bottom_bar;
  const hasBottomBar = Boolean(bottomBar && bottomBar.trim());

  if (!hasColumns && !hasBottomBar && legalLinks.length === 0) return null;

  return (
    <footer className="border-t border-border">
      {hasColumns && (
        <div className="mx-auto grid w-full max-w-[1184px] gap-8 px-5 py-10 text-[13px] text-muted sm:grid-cols-3 lg:px-12">
          {columns.map((markdown, i) =>
            markdown && markdown.trim() ? (
              <div key={i} className="notturni-prose" dangerouslySetInnerHTML={{ __html: renderSimpleMarkdown(markdown) }} />
            ) : (
              <div key={i} />
            )
          )}
        </div>
      )}
      {legalLinks.length > 0 && (
        <nav
          aria-label={t("legal")}
          className="mx-auto flex w-full max-w-[1184px] flex-wrap gap-x-5 gap-y-1 border-t border-border px-5 py-3 text-[12px] text-muted lg:px-12"
        >
          {legalLinks.map((l) => (
            <Link key={l.doc} href={`/p/${l.slug}`} className="no-underline hover:text-foreground">
              {l.title}
            </Link>
          ))}
        </nav>
      )}
      {hasBottomBar && (
        <div className="border-t border-border">
          <div
            className="notturni-prose mx-auto w-full max-w-[1184px] px-5 py-3 text-[12px] text-muted lg:px-12"
            dangerouslySetInnerHTML={{ __html: renderSimpleMarkdown(bottomBar as string) }}
          />
        </div>
      )}
    </footer>
  );
}
