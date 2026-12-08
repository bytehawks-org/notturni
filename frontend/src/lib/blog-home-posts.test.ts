import { describe, expect, it } from "vitest";

import { archiveYearsMonths, postDate, postYearMonth, sortPostsByDate } from "@/lib/blog-home-posts";

const post = (id: string, published_at: string | null, created_at = "2020-01-01T00:00:00Z") => ({ id, published_at, created_at });

describe("postDate", () => {
  it("uses published_at and falls back to created_at", () => {
    expect(postDate(post("a", "2026-03-01T10:00:00Z"))).toBe("2026-03-01T10:00:00Z");
    expect(postDate(post("b", null, "2025-05-05T00:00:00Z"))).toBe("2025-05-05T00:00:00Z");
  });
});

describe("postYearMonth", () => {
  it("reads year and month in UTC", () => {
    // 2026-01-01 00:30 in Rome is still 2025-12-31 in UTC
    expect(postYearMonth(post("a", "2025-12-31T23:30:00Z"))).toEqual({ year: 2025, month: 12 });
  });

  it("returns null for an invalid date", () => {
    expect(postYearMonth(post("a", "not a date", "not a date"))).toBeNull();
  });
});

describe("sortPostsByDate", () => {
  it("sorts newest first by published_at, falling back to created_at", () => {
    const sorted = sortPostsByDate([
      post("old", "2024-01-01T00:00:00Z"),
      post("draft-recent", null, "2026-02-01T00:00:00Z"),
      post("new", "2025-06-01T00:00:00Z"),
    ]);
    expect(sorted.map((p) => p.id)).toEqual(["draft-recent", "new", "old"]);
  });

  it("does not change the input array and puts invalid dates last", () => {
    const input = [post("bad", "nope", "nope"), post("ok", "2024-01-01T00:00:00Z")];
    const sorted = sortPostsByDate(input);
    expect(sorted.map((p) => p.id)).toEqual(["ok", "bad"]);
    expect(input.map((p) => p.id)).toEqual(["bad", "ok"]);
  });
});

describe("archiveYearsMonths", () => {
  it("counts posts per year and per month, newest first", () => {
    const years = archiveYearsMonths([
      post("1", "2026-03-10T00:00:00Z"),
      post("2", "2026-03-20T00:00:00Z"),
      post("3", "2026-01-02T00:00:00Z"),
      post("4", "2025-12-31T12:00:00Z"),
    ]);
    expect(years).toEqual([
      {
        year: 2026,
        count: 3,
        months: [
          { month: 3, count: 2 },
          { month: 1, count: 1 },
        ],
      },
      { year: 2025, count: 1, months: [{ month: 12, count: 1 }] },
    ]);
  });

  it("uses created_at for drafts and skips posts without a valid date", () => {
    const years = archiveYearsMonths([post("draft", null, "2024-07-01T00:00:00Z"), post("bad", "x", "y")]);
    expect(years).toEqual([{ year: 2024, count: 1, months: [{ month: 7, count: 1 }] }]);
  });

  it("returns an empty list for no posts", () => {
    expect(archiveYearsMonths([])).toEqual([]);
  });
});
