import Link from "next/link";

import { archiveMonthName, type ArchiveQuery } from "@/lib/archive";

/**
 * Search, year and month filters and pager for the public archive pages.
 * Server-rendered: the form is a plain GET form, so it works without JavaScript
 * and every state is a shareable URL.
 */

const FOCUS = "focus-visible:outline-2 focus-visible:outline-primary";
const FIELD = `min-h-11 rounded-md border border-border bg-surface px-3 text-[15px] text-foreground ${FOCUS}`;

export interface ArchiveFormLabels {
  legend: string;
  searchLabel: string;
  searchPlaceholder: string;
  yearLabel: string;
  yearAll: string;
  monthLabel: string;
  monthAll: string;
  submit: string;
  reset: string;
}

/** Builds the labels of the form and pager from the `ArchiveControls` namespace. */
export function archiveControlLabels(t: (key: string, values?: Record<string, number>) => string) {
  const form: ArchiveFormLabels = {
    legend: t("filtersLabel"),
    searchLabel: t("searchLabel"),
    searchPlaceholder: t("searchPlaceholder"),
    yearLabel: t("yearLabel"),
    yearAll: t("yearAll"),
    monthLabel: t("monthLabel"),
    monthAll: t("monthAll"),
    submit: t("submit"),
    reset: t("reset"),
  };
  const pager = (page: number, total: number) => ({
    label: t("pagerLabel"),
    previous: t("previous"),
    next: t("next"),
    status: t("pageStatus", { page, total }),
  });
  return { form, pager };
}

/** Number of active filters (search, year, month, plus `extra` page-specific chips such as a
 * non-default kind or sort), shown on the collapsed filter summary. */
export function archiveActiveFilterCount(query: ArchiveQuery, extra = 0): number {
  return [query.q !== "", query.year !== null, query.month !== null].filter(Boolean).length + extra;
}

export interface ArchiveSearchFormProps {
  /** Path of the page, without query string. */
  action: string;
  query: ArchiveQuery;
  /** Years present in the content, newest first. */
  years: number[];
  locale: string;
  /** Other parameters that must survive a filter change (for example sort, kind, view). */
  hidden: Record<string, string | undefined>;
  /** URL of the page with the filters cleared, shown only when a filter is active. */
  resetHref: string;
  labels: ArchiveFormLabels;
}

export function ArchiveSearchForm({ action, query, years, locale, hidden, resetHref, labels }: ArchiveSearchFormProps) {
  const filterActive = query.q !== "" || query.year !== null || query.month !== null;
  return (
    <form method="get" action={action} role="search" className="mt-6 flex flex-col gap-3 border-y border-border py-4 md:flex-row md:flex-wrap md:items-end md:gap-4">
      <fieldset className="contents">
        <legend className="sr-only">{labels.legend}</legend>
        {Object.entries(hidden).map(([name, value]) =>
          value ? <input key={name} type="hidden" name={name} value={value} /> : null,
        )}
        <label className="flex min-w-0 flex-col gap-1 text-[13px] text-muted md:min-w-[220px] md:flex-1">
          {labels.searchLabel}
          <input type="search" name="q" defaultValue={query.q} maxLength={100} placeholder={labels.searchPlaceholder} className={`${FIELD} w-full`} />
        </label>
        <label className="flex flex-col gap-1 text-[13px] text-muted">
          {labels.yearLabel}
          <select name="year" defaultValue={query.year ? String(query.year) : ""} className={FIELD}>
            <option value="">{labels.yearAll}</option>
            {years.map((year) => (
              <option key={year} value={year}>
                {year}
              </option>
            ))}
          </select>
        </label>
        <label className="flex flex-col gap-1 text-[13px] text-muted">
          {labels.monthLabel}
          <select name="month" defaultValue={query.month ? String(query.month) : ""} className={FIELD}>
            <option value="">{labels.monthAll}</option>
            {Array.from({ length: 12 }, (_, i) => (
              <option key={i + 1} value={i + 1}>
                {archiveMonthName(locale, i + 1)}
              </option>
            ))}
          </select>
        </label>
        <div className="flex flex-wrap items-center gap-3">
          <button type="submit" className={`min-h-11 rounded-md bg-primary px-4 text-[15px] font-semibold text-background ${FOCUS}`}>
            {labels.submit}
          </button>
          {filterActive && (
            <Link href={resetHref} className={`inline-flex min-h-11 items-center text-[15px] text-primary underline-offset-2 hover:underline ${FOCUS}`}>
              {labels.reset}
            </Link>
          )}
        </div>
      </fieldset>
    </form>
  );
}

export interface ArchivePagerProps {
  page: number;
  pageCount: number;
  prevHref: string;
  nextHref: string;
  labels: { label: string; previous: string; next: string; status: string };
}

/** Previous and next links with "page X of Y". Hidden when everything fits on one page. */
export function ArchivePager({ page, pageCount, prevHref, nextHref, labels }: ArchivePagerProps) {
  if (pageCount <= 1) return null;
  const linkClass = `inline-flex min-h-11 min-w-11 items-center justify-center rounded-md px-3 text-[15px] text-primary no-underline hover:underline ${FOCUS}`;
  return (
    <nav aria-label={labels.label} className="mt-8 flex flex-wrap items-center justify-between gap-3 border-t border-border pt-4 text-[14px] text-muted">
      {page > 1 ? <Link href={prevHref} rel="prev" className={linkClass}>{labels.previous}</Link> : <span />}
      <span>{labels.status}</span>
      {page < pageCount ? <Link href={nextHref} rel="next" className={linkClass}>{labels.next}</Link> : <span />}
    </nav>
  );
}
