"use client";

import { useLocale, useTranslations } from "next-intl";
import { useCallback, useState } from "react";

import { archiveMonthName } from "@/lib/archive";

/**
 * Client state of one archive list: text search, year, month and page.
 * Every change of search, year or month returns to page 1. `onReset` runs on every change
 * (filter or page), so the caller can clear anything that refers to the visible page, such as a selection.
 */
export function useArchiveView(onReset?: () => void) {
  const [q, setQState] = useState("");
  const [year, setYearState] = useState<number | null>(null);
  const [month, setMonthState] = useState<number | null>(null);
  const [page, setPageState] = useState(1);

  const reset = useCallback(() => onReset?.(), [onReset]);

  const setQ = useCallback(
    (value: string) => {
      setQState(value);
      setPageState(1);
      reset();
    },
    [reset],
  );
  const setYear = useCallback(
    (value: number | null) => {
      setYearState(value);
      setPageState(1);
      reset();
    },
    [reset],
  );
  const setMonth = useCallback(
    (value: number | null) => {
      setMonthState(value);
      setPageState(1);
      reset();
    },
    [reset],
  );
  const setPage = useCallback(
    (value: number) => {
      setPageState(value);
      reset();
    },
    [reset],
  );

  return { q, year, month, page, setQ, setYear, setMonth, setPage };
}

export interface ArchiveControlsProps {
  /** Prefix for the element ids, so two lists on one page do not clash. */
  idPrefix: string;
  q: string;
  year: number | null;
  month: number | null;
  /** Years that have at least one item, newest first. */
  years: number[];
  onQChange: (q: string) => void;
  onYearChange: (year: number | null) => void;
  onMonthChange: (month: number | null) => void;
  /** Placeholder of the search field. */
  placeholder?: string;
  /** Search label shown above the field. Defaults to the shared "Search" label. */
  searchLabel?: string;
}

/** Search field plus year and month selects, shared by every archive list in the dashboard. */
export function ArchiveControls(props: ArchiveControlsProps) {
  const { idPrefix, q, year, month, years, onQChange, onYearChange, onMonthChange, placeholder, searchLabel } = props;
  const t = useTranslations("DashboardArchive");
  const locale = useLocale();
  const selectClass = "rounded-lg border border-border bg-background px-2 py-2 text-sm text-foreground focus:border-primary focus:outline-none";

  return (
    <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto_auto] sm:items-end">
      <label htmlFor={`${idPrefix}-search`} className="flex flex-col gap-1 text-[13px] text-muted">
        {searchLabel ?? t("search")}
        <input
          id={`${idPrefix}-search`}
          type="search"
          value={q}
          onChange={(e) => onQChange(e.target.value)}
          placeholder={placeholder ?? t("searchPlaceholder")}
          className="rounded-lg border border-border bg-background px-3 py-2 text-sm text-foreground focus:border-primary focus:outline-none"
        />
      </label>
      <label htmlFor={`${idPrefix}-year`} className="flex flex-col gap-1 text-[13px] text-muted">
        {t("year")}
        <select
          id={`${idPrefix}-year`}
          value={year === null ? "" : String(year)}
          onChange={(e) => onYearChange(e.target.value === "" ? null : Number(e.target.value))}
          className={selectClass}
        >
          <option value="">{t("allYears")}</option>
          {years.map((y) => (
            <option key={y} value={y}>
              {y}
            </option>
          ))}
        </select>
      </label>
      <label htmlFor={`${idPrefix}-month`} className="flex flex-col gap-1 text-[13px] text-muted">
        {t("month")}
        <select
          id={`${idPrefix}-month`}
          value={month === null ? "" : String(month)}
          onChange={(e) => onMonthChange(e.target.value === "" ? null : Number(e.target.value))}
          className={selectClass}
        >
          <option value="">{t("allMonths")}</option>
          {Array.from({ length: 12 }, (_, i) => i + 1).map((m) => (
            <option key={m} value={m}>
              {archiveMonthName(locale, m)}
            </option>
          ))}
        </select>
      </label>
    </div>
  );
}

export interface ArchivePagerProps {
  /** Current page, 1-based. */
  page: number;
  pageCount: number;
  onPageChange: (page: number) => void;
}

/** Previous and next buttons with the page counter. Renders nothing when everything fits on one page. */
export function ArchivePager({ page, pageCount, onPageChange }: ArchivePagerProps) {
  const t = useTranslations("DashboardArchive");
  if (pageCount <= 1) return null;
  const buttonClass =
    "min-h-11 rounded-lg border border-border px-3 text-sm text-foreground hover:border-primary focus-visible:ring-2 focus-visible:ring-primary disabled:opacity-50";

  return (
    <nav aria-label={t("pagination")} className="flex flex-wrap items-center justify-center gap-3 text-sm text-muted">
      <button type="button" className={buttonClass} disabled={page <= 1} onClick={() => onPageChange(page - 1)}>
        {t("previous")}
      </button>
      <span>{t("pageOf", { page, pages: pageCount })}</span>
      <button type="button" className={buttonClass} disabled={page >= pageCount} onClick={() => onPageChange(page + 1)}>
        {t("next")}
      </button>
    </nav>
  );
}
