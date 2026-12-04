"use client";

import { useLocale, useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { ArchiveControls, ArchivePager, useArchiveView } from "@/components/archive/ArchiveControls";
import { Alert } from "@/components/ui/Alert";
import { EmptyState, SkeletonRows } from "@/components/ui/States";
import { ApiClientError, api } from "@/lib/api";
import { ARCHIVE_PAGE_SIZE, filterArchive, listArchiveYears, paginateArchive } from "@/lib/archive";
import { useAuth } from "@/lib/auth-context";
import { formatDate } from "@/lib/format";
import type { MyLinkBibliographyEntry } from "@/lib/types";

function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

/** Vista "tutti i miei blog", generalizza la
 * bibliografia dei link del singolo blog (/{blog}/link) a tutti i blog
 * dell'utente insieme, con l'attribuzione del blog per citazione. */
export default function MyLinksPage() {
  const { authFetch } = useAuth();
  const t = useTranslations("MyLinksPage");
  const tc = useTranslations("Common");
  const ta = useTranslations("DashboardArchive");
  const locale = useLocale();
  const [entries, setEntries] = useState<MyLinkBibliographyEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const view = useArchiveView();

  const load = useCallback(() => {
    authFetch((token) => api.users.myLinks(token))
      .then(setEntries)
      .catch((err) => setError(err instanceof ApiClientError ? err.message : tc("unexpectedError")));
  }, [authFetch, tc]);

  useEffect(load, [load]);

  // Search over the URL, its text and the citing posts; period over the citation dates.
  const all = entries ?? [];
  const matched = filterArchive(
    all,
    {
      text: (e) => [e.url, e.link_text, ...e.citations.flatMap((c) => [c.post_title, c.blog_title])],
      dates: (e) => e.citations.map((c) => c.used_at),
    },
    view,
  );
  const years = listArchiveYears(all, (e) => e.citations.map((c) => c.used_at));
  // Pages hold whole links; the page is then grouped by host, so a host can continue on the next page.
  const pageData = paginateArchive(matched, view.page, ARCHIVE_PAGE_SIZE);
  const groups = new Map<string, MyLinkBibliographyEntry[]>();
  for (const entry of pageData.items) {
    const host = hostOf(entry.url);
    groups.set(host, [...(groups.get(host) ?? []), entry]);
  }
  const sortedGroups = [...groups.entries()].sort((a, b) => b[1].length - a[1].length);

  return (
    <div className="mx-auto max-w-3xl">
      <div className="mb-5 flex flex-col gap-0.5">
        <h1 className="font-serif text-2xl font-medium text-foreground">{t("title")}</h1>
        <p className="text-[13px] text-muted">{t("subtitle")}</p>
      </div>

      {error && (
        <div className="mb-5">
          <Alert kind="error">{error}</Alert>
        </div>
      )}

      {entries === null && !error && <SkeletonRows rows={4} />}
      {entries !== null && entries.length === 0 && <EmptyState glyph="⛓" title={t("emptyTitle")} body={t("emptyBody")} />}
      {entries !== null && entries.length > 0 && (
        <div className="mb-6">
          <ArchiveControls
            idPrefix="links"
            q={view.q}
            year={view.year}
            month={view.month}
            years={years}
            onQChange={view.setQ}
            onYearChange={view.setYear}
            onMonthChange={view.setMonth}
          />
        </div>
      )}
      {matched.length === 0 && entries !== null && entries.length > 0 && <p className="text-sm text-muted">{ta("noMatch")}</p>}
      {sortedGroups.length > 0 && (
        <div className="flex flex-col gap-6">
          {sortedGroups.map(([host, items]) => (
            <section key={host} className="flex flex-col gap-2.5 border-t border-border pt-3.5">
              <h2 className="font-serif text-[17px]">{host}</h2>
              <ul className="flex flex-col gap-3">
                {items.map((entry) => (
                  <li key={entry.url} className="flex min-w-0 flex-col gap-1">
                    <a
                      href={entry.url}
                      target="_blank"
                      rel="noopener noreferrer nofollow"
                      className="text-[15px] font-medium text-foreground no-underline hover:text-primary"
                    >
                      {entry.link_text || entry.url}
                    </a>
                    <span className="truncate font-mono text-[13px] text-muted">{entry.url}</span>
                    <div className="flex flex-wrap gap-x-2 gap-y-1 text-xs text-muted">
                      {entry.citations.map((c, i) => (
                        <span key={`${c.blog_slug}-${c.permalink}-${i}`}>
                          <span className="font-semibold uppercase tracking-[.04em] text-primary">{c.blog_title}</span>
                          {" · "}
                          {c.post_title}
                          {c.used_at &&
                            ` · ${formatDate(c.used_at, locale, { day: "numeric", month: "short", year: "numeric" })}`}
                        </span>
                      ))}
                    </div>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}
      <ArchivePager page={pageData.page} pageCount={pageData.pageCount} onPageChange={view.setPage} />
    </div>
  );
}
