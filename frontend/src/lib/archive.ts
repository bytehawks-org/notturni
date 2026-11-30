/**
 * Pure helpers for the public archive pages (bibliografia, media, link):
 * query parsing, text search, year/month filter, pagination and URL building.
 *
 * No imports, no I/O: safe on the server and in client components.
 * Dates are ISO strings; comparisons use UTC.
 */

export const ARCHIVE_PAGE_SIZE = 20;
export const ARCHIVE_IMAGE_PAGE_SIZE = 24;
export const ARCHIVE_QUERY_MAX_LENGTH = 100;

/** Shape of Next.js `searchParams` values. */
export type ArchiveParams = Record<string, string | string[] | undefined>;

export interface ArchiveQuery {
  /** Trimmed search text; empty when absent or longer than the limit. */
  q: string;
  /** Four-digit year, or null. */
  year: number | null;
  /** Month 1-12, or null. A month without year matches that month of any year. */
  month: number | null;
  /** 1-based page number, at least 1. */
  page: number;
}

export interface ArchiveAccessors<T> {
  /** Strings searched by the query (all words must match one of the whole set). */
  text: (item: T) => (string | null | undefined)[];
  /** ISO dates used by the period filter; the item matches if ANY date is in the period. */
  dates: (item: T) => (string | null | undefined)[];
}

export interface ArchivePage<T> {
  items: T[];
  /** Effective page after clamping to the available range. */
  page: number;
  pageCount: number;
  total: number;
  /** Index of the first item of this page in the full list. */
  offset: number;
}

const firstValue = (value: string | string[] | undefined): string | undefined => (Array.isArray(value) ? value[0] : value);

/**
 * Reads the archive parameters from a URL. Invalid values are ignored
 * (they fall back to the default), never rejected.
 */
export function parseArchiveQuery(params: ArchiveParams): ArchiveQuery {
  const q = (firstValue(params.q) ?? "").trim();
  const yearRaw = firstValue(params.year) ?? "";
  const monthRaw = firstValue(params.month) ?? "";
  const pageRaw = firstValue(params.page) ?? "";

  const year = /^\d{4}$/.test(yearRaw) && Number(yearRaw) > 0 ? Number(yearRaw) : null;
  const month = /^\d{1,2}$/.test(monthRaw) && Number(monthRaw) >= 1 && Number(monthRaw) <= 12 ? Number(monthRaw) : null;
  const page = /^\d{1,6}$/.test(pageRaw) && Number(pageRaw) >= 1 ? Number(pageRaw) : 1;

  return {
    q: q.length <= ARCHIVE_QUERY_MAX_LENGTH ? q : "",
    year,
    month,
    page,
  };
}

/** Lower case, accent free, single spaces. Used on both the query and the items. */
export function normalizeArchiveText(value: string): string {
  return value
    .normalize("NFKD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/\s+/g, " ")
    .trim();
}

/** Year and month (UTC) of an ISO date, or null when the value is missing or invalid. */
function utcYearMonth(value: string | null | undefined): { year: number; month: number } | null {
  if (!value) return null;
  const time = Date.parse(value);
  if (Number.isNaN(time)) return null;
  const date = new Date(time);
  return { year: date.getUTCFullYear(), month: date.getUTCMonth() + 1 };
}

/**
 * Keeps the items that match the query.
 * - Text: every word of `q` must appear in the searched strings (case and accent insensitive).
 * - Period: only when `year` or `month` is set. Items without a valid date are excluded.
 */
export function filterArchive<T>(
  items: readonly T[],
  accessors: ArchiveAccessors<T>,
  query: Pick<ArchiveQuery, "q" | "year" | "month">,
): T[] {
  const words = normalizeArchiveText(query.q).split(" ").filter(Boolean);
  const periodActive = query.year !== null || query.month !== null;

  return items.filter((item) => {
    if (words.length > 0) {
      const haystack = accessors
        .text(item)
        .map((value) => normalizeArchiveText(value ?? ""))
        .filter(Boolean)
        .join("\n");
      if (!words.every((word) => haystack.includes(word))) return false;
    }
    if (periodActive) {
      const matches = accessors.dates(item).some((value) => {
        const ym = utcYearMonth(value);
        return ym !== null && (query.year === null || ym.year === query.year) && (query.month === null || ym.month === query.month);
      });
      if (!matches) return false;
    }
    return true;
  });
}

/** Distinct years of the dates, newest first. Used to fill the year filter. */
export function listArchiveYears<T>(items: readonly T[], dates: ArchiveAccessors<T>["dates"]): number[] {
  const years = new Set<number>();
  for (const item of items) {
    for (const value of dates(item)) {
      const ym = utcYearMonth(value);
      if (ym) years.add(ym.year);
    }
  }
  return [...years].sort((a, b) => b - a);
}

/** Cuts one page out of the list. The requested page is clamped to the valid range. */
export function paginateArchive<T>(items: readonly T[], page: number, pageSize: number): ArchivePage<T> {
  const total = items.length;
  const pageCount = Math.max(1, Math.ceil(total / pageSize));
  const current = Math.min(Math.max(1, Math.floor(page)), pageCount);
  const offset = (current - 1) * pageSize;
  return { items: items.slice(offset, offset + pageSize), page: current, pageCount, total, offset };
}

/**
 * Builds a page URL. Keeps the parameters in `current` (for example `sort`, `kind`, `view`),
 * applies `changes` (null, undefined or "" removes a key) and drops `page`
 * when a filter changes and `page` is not given explicitly. Page 1 is not written.
 */
export function archiveHref(
  basePath: string,
  current: ArchiveParams,
  changes: Partial<Record<"q" | "year" | "month" | "page" | string, string | number | null | undefined>> = {},
): string {
  const values = new Map<string, string>();
  for (const [key, value] of Object.entries(current)) {
    const v = firstValue(value);
    if (v) values.set(key, v);
  }
  const filterChanged = ["q", "year", "month"].some((key) => key in changes);
  if (filterChanged && !("page" in changes)) values.delete("page");

  for (const [key, value] of Object.entries(changes)) {
    const v = value === null || value === undefined ? "" : String(value);
    if (v === "") values.delete(key);
    else values.set(key, v);
  }
  if (values.get("page") === "1") values.delete("page");

  const search = new URLSearchParams([...values.entries()]).toString();
  return search ? `${basePath}?${search}` : basePath;
}

/** Localized month name (1-12) for the select labels. */
export function archiveMonthName(locale: string, month: number): string {
  return new Intl.DateTimeFormat(locale, { month: "long", timeZone: "UTC" }).format(new Date(Date.UTC(2000, month - 1, 1)));
}
