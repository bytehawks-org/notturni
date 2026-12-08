import type { Post } from "@/lib/types";

/** Fields the home ordering and the archive read from a post. */
type DatedPost = Pick<Post, "published_at" | "created_at">;

/** Date of a post used for ordering and archive: `published_at`, or `created_at` when not published. */
export function postDate(post: DatedPost): string {
  return post.published_at ?? post.created_at;
}

/** Year and month (UTC) of a post date, or null when the date is missing or invalid.
 * UTC matches the period filter in `lib/archive.ts`. */
export function postYearMonth(post: DatedPost): { year: number; month: number } | null {
  const time = Date.parse(postDate(post));
  if (Number.isNaN(time)) return null;
  const date = new Date(time);
  return { year: date.getUTCFullYear(), month: date.getUTCMonth() + 1 };
}

/** Returns a new array sorted newest first by `postDate`. Posts with an invalid date sort last.
 * The input array is not changed. */
export function sortPostsByDate<T extends DatedPost>(posts: readonly T[]): T[] {
  const time = (post: T): number => {
    const value = Date.parse(postDate(post));
    return Number.isNaN(value) ? 0 : value;
  };
  return [...posts].sort((a, b) => time(b) - time(a));
}

/** One year of the archive widget: total posts and the months that have posts, newest first. */
export interface ArchiveYear {
  year: number;
  count: number;
  months: { month: number; count: number }[];
}

/** Counts the posts per year and per month, newest first. Posts without a valid date are not counted. */
export function archiveYearsMonths(posts: readonly DatedPost[]): ArchiveYear[] {
  const byYear = new Map<number, Map<number, number>>();
  for (const post of posts) {
    const ym = postYearMonth(post);
    if (!ym) continue;
    const months = byYear.get(ym.year) ?? new Map<number, number>();
    months.set(ym.month, (months.get(ym.month) ?? 0) + 1);
    byYear.set(ym.year, months);
  }
  return [...byYear.entries()]
    .sort(([a], [b]) => b - a)
    .map(([year, months]) => {
      const monthList = [...months.entries()]
        .sort(([a], [b]) => b - a)
        .map(([month, count]) => ({ month, count }));
      return { year, count: monthList.reduce((sum, m) => sum + m.count, 0), months: monthList };
    });
}
