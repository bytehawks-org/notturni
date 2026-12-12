/** Test double of the backend archive pages (`GET /blogs/{slug}/…/page`): the same search, filter, sort
 * and pagination rules as the API, built on the frontend archive helpers. */
import { filterArchive, listArchiveYears, paginateArchive } from "@/lib/archive";
import type { ArchivePageQuery } from "@/lib/server-api";
import type { ArchiveResult, BibliographyEntry, LinkBibliographyEntry, MediaBibliographyEntry } from "@/lib/types";

const dates = (e: { citations: { used_at: string | null }[] }) => e.citations.map((c) => c.used_at);

function pageOf<T>(items: T[], q: ArchivePageQuery, years: number[], extra: Partial<ArchiveResult<T>> = {}): ArchiveResult<T> {
  const size = q.page_size ?? 20;
  const p = paginateArchive(items, q.page ?? 1, size);
  return { items: p.items, total: p.total, page: p.page, page_count: p.pageCount, page_size: size, offset: p.offset, years, ...extra };
}

const period = (q: ArchivePageQuery) => ({ q: q.q ?? "", year: q.year ?? null, month: q.month ?? null });

export function bibliographyPage(all: BibliographyEntry[], q: ArchivePageQuery): ArchiveResult<BibliographyEntry> {
  const kinds = (["book", "article", "web", "note"] as const).filter((k) => all.some((e) => e.kind === k));
  const ofKind = q.kind ? all.filter((e) => e.kind === q.kind) : all;
  const found = filterArchive(ofKind, { text: (e) => [e.content, e.title, e.author, e.source, ...e.citations.map((c) => c.post_title)], dates }, period(q));
  const sorted = q.sort === "cited" ? [...found].sort((a, b) => b.citations.length - a.citations.length) : found;
  return pageOf(sorted, q, listArchiveYears(ofKind, dates), {
    kinds: [...kinds],
    kind_counts: Object.fromEntries(kinds.map((k) => [k, all.filter((e) => e.kind === k).length])),
    all_total: all.length,
    post_count: new Set(all.flatMap((e) => e.citations.map((c) => c.permalink))).size,
  });
}

export function mediaPage(all: MediaBibliographyEntry[], q: ArchivePageQuery): ArchiveResult<MediaBibliographyEntry> {
  const found = filterArchive(
    all,
    { text: (e) => [e.title, e.alt_text, e.caption, ...e.tags, ...e.inherited_tags, ...e.citations.map((c) => c.post_title)], dates },
    period(q),
  );
  return pageOf(found, q, listArchiveYears(all, dates));
}

const hostOf = (url: string) => {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
};

export function linksPage(all: LinkBibliographyEntry[], q: ArchivePageQuery): ArchiveResult<LinkBibliographyEntry> {
  const found = filterArchive(all, { text: (e) => [e.url, e.link_text, ...e.citations.map((c) => c.post_title)], dates }, period(q));
  const groups = new Map<string, LinkBibliographyEntry[]>();
  for (const e of found) groups.set(hostOf(e.url), [...(groups.get(hostOf(e.url)) ?? []), e]);
  const ordered = [...groups.values()].sort((a, b) => b.length - a.length).flat();
  return pageOf(ordered, q, listArchiveYears(all, dates), { hosts: groups.size });
}
