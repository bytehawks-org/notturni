/** Results per page on the search pages. */
export const SEARCH_PAGE_SIZE = 20;

/** Last requestable page. A huge value would produce a non-integer `offset` for the backend. */
const MAX_SEARCH_PAGE = 1000;

/** Page number from the query string. Missing, non-numeric or < 1 becomes 1. The maximum is `MAX_SEARCH_PAGE`. */
export function parseSearchPage(raw: string | undefined): number {
  const page = Math.floor(Number(raw));
  return Number.isFinite(page) && page >= 1 ? Math.min(page, MAX_SEARCH_PAGE) : 1;
}

/** Link to a results page. Keeps `q` (URL encoded). Page 1 has no `page` parameter. */
export function searchPageHref(basePath: string, q: string, page: number): string {
  const pageParam = page > 1 ? `&page=${page}` : "";
  return `${basePath}/search?q=${encodeURIComponent(q)}${pageParam}`;
}
