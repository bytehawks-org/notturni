import type { Post } from "./types";
import { SEARCH_PAGE_SIZE } from "./search-pagination";
import { SearchRateLimitedError } from "./server-api";

export interface SearchResultsPage {
  /** At most `SEARCH_PAGE_SIZE` results for the requested page. */
  items: Post[];
  /** At least one result exists beyond this page. */
  hasNext: boolean;
  /** The API responded 429: the page shows a message, not an error. */
  rateLimited: boolean;
}

/** Loads a page of results, requesting one extra, to know whether the next page exists.
 * Any other error is propagated. */
export async function fetchSearchResultsPage(
  load: (options: { limit: number; offset: number }) => Promise<Post[] | null>,
  page: number
): Promise<SearchResultsPage> {
  try {
    const fetched =
      (await load({ limit: SEARCH_PAGE_SIZE + 1, offset: (page - 1) * SEARCH_PAGE_SIZE })) ?? [];
    return {
      items: fetched.slice(0, SEARCH_PAGE_SIZE),
      hasNext: fetched.length > SEARCH_PAGE_SIZE,
      rateLimited: false,
    };
  } catch (error) {
    if (error instanceof SearchRateLimitedError) return { items: [], hasNext: false, rateLimited: true };
    throw error;
  }
}
