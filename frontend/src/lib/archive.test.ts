import { describe, expect, it } from "vitest";

import { ARCHIVE_QUERY_MAX_LENGTH, archiveHref, archiveMonthName, filterArchive, listArchiveYears, paginateArchive, parseArchiveQuery } from "@/lib/archive";

interface Item {
  title: string;
  tags: string[];
  dates: (string | null)[];
}

const accessors = {
  text: (item: Item) => [item.title, ...item.tags],
  dates: (item: Item) => item.dates,
};

const items: Item[] = [
  { title: "Città di Perùgia", tags: ["viaggi"], dates: ["2024-03-10T12:00:00Z"] },
  { title: "Notturno sul mare", tags: [], dates: ["2025-01-05T08:00:00Z", "2023-07-01T00:00:00Z"] },
  { title: "Senza data", tags: ["misc"], dates: [] },
];

describe("parseArchiveQuery", () => {
  it("returns defaults for empty parameters", () => {
    expect(parseArchiveQuery({})).toEqual({ q: "", year: null, month: null, page: 1 });
  });

  it("reads valid values and trims the search text", () => {
    expect(parseArchiveQuery({ q: "  mare ", year: "2025", month: "3", page: "4" })).toEqual({ q: "mare", year: 2025, month: 3, page: 4 });
  });

  it("ignores invalid values", () => {
    expect(parseArchiveQuery({ year: "25", month: "13", page: "0" })).toEqual({ q: "", year: null, month: null, page: 1 });
    expect(parseArchiveQuery({ month: "0", page: "abc" })).toEqual({ q: "", year: null, month: null, page: 1 });
    expect(parseArchiveQuery({ year: "0000" })).toEqual({ q: "", year: null, month: null, page: 1 });
  });

  it("drops a search text longer than the limit", () => {
    expect(parseArchiveQuery({ q: "a".repeat(ARCHIVE_QUERY_MAX_LENGTH) }).q).toHaveLength(ARCHIVE_QUERY_MAX_LENGTH);
    expect(parseArchiveQuery({ q: "a".repeat(ARCHIVE_QUERY_MAX_LENGTH + 1) }).q).toBe("");
  });

  it("uses the first value of a repeated parameter", () => {
    expect(parseArchiveQuery({ q: ["uno", "due"] }).q).toBe("uno");
  });
});

describe("filterArchive", () => {
  it("matches case and accent insensitively", () => {
    expect(filterArchive(items, accessors, { q: "PERUGIA", year: null, month: null })).toEqual([items[0]]);
  });

  it("requires every word to match", () => {
    expect(filterArchive(items, accessors, { q: "mare 2025", year: null, month: null })).toEqual([]);
    expect(filterArchive(items, accessors, { q: "notturno mare", year: null, month: null })).toEqual([items[1]]);
  });

  it("does not match words across different fields", () => {
    expect(filterArchive(items, accessors, { q: "sul viaggi", year: null, month: null })).toEqual([]);
  });

  it("filters by year when any date falls in it", () => {
    expect(filterArchive(items, accessors, { q: "", year: 2023, month: null })).toEqual([items[1]]);
  });

  it("filters by month of any year", () => {
    expect(filterArchive(items, accessors, { q: "", year: null, month: 3 })).toEqual([items[0]]);
  });

  it("combines year and month", () => {
    expect(filterArchive(items, accessors, { q: "", year: 2025, month: 1 })).toEqual([items[1]]);
    expect(filterArchive(items, accessors, { q: "", year: 2025, month: 2 })).toEqual([]);
  });

  it("uses UTC for the period", () => {
    const late: Item = { title: "x", tags: [], dates: ["2024-02-29T23:30:00-02:00"] };
    expect(filterArchive([late], accessors, { q: "", year: null, month: 3 })).toEqual([late]);
  });

  it("excludes items without dates only when a period is active", () => {
    expect(filterArchive(items, accessors, { q: "", year: null, month: null })).toHaveLength(3);
    expect(filterArchive(items, accessors, { q: "", year: 2024, month: null })).not.toContainEqual(items[2]);
  });
});

describe("listArchiveYears", () => {
  it("returns distinct years, newest first", () => {
    expect(listArchiveYears(items, accessors.dates)).toEqual([2025, 2024, 2023]);
  });
});

describe("paginateArchive", () => {
  const list = Array.from({ length: 45 }, (_, i) => i + 1);

  it("cuts the requested page", () => {
    const page = paginateArchive(list, 2, 20);
    expect(page).toEqual({ items: list.slice(20, 40), page: 2, pageCount: 3, total: 45, offset: 20 });
  });

  it("clamps a page past the end", () => {
    expect(paginateArchive(list, 99, 20).page).toBe(3);
  });

  it("returns one empty page for an empty list", () => {
    expect(paginateArchive([], 5, 20)).toEqual({ items: [], page: 1, pageCount: 1, total: 0, offset: 0 });
  });
});

describe("archiveHref", () => {
  it("returns the base path when nothing is set", () => {
    expect(archiveHref("/diario/media", {})).toBe("/diario/media");
  });

  it("keeps the other parameters and resets page when a filter changes", () => {
    expect(archiveHref("/diario/bibliografia", { sort: "cited", page: "3" }, { year: 2024 })).toBe("/diario/bibliografia?sort=cited&year=2024");
  });

  it("keeps page when it is given explicitly", () => {
    expect(archiveHref("/x", { q: "a", page: "2" }, { page: 3 })).toBe("/x?q=a&page=3");
  });

  it("removes a key set to empty and does not write page 1", () => {
    expect(archiveHref("/x", { q: "a", year: "2024" }, { q: "", page: 1 })).toBe("/x?year=2024");
  });

  it("encodes the search text", () => {
    expect(archiveHref("/x", {}, { q: "città & mare" })).toBe("/x?q=citt%C3%A0+%26+mare");
  });
});

describe("archiveMonthName", () => {
  it("returns the localized month name", () => {
    expect(archiveMonthName("en", 1)).toBe("January");
    expect(archiveMonthName("it", 12)).toBe("dicembre");
  });
});
