import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));

import { HOME_VIEWS, blogCardStyle, blogHomeView, blogStreamCount } from "@/components/blog/BlogPageShell";
import type { BlogConfig } from "@/lib/types";

describe("blogHomeView", () => {
  it("returns every valid view", () => {
    for (const view of HOME_VIEWS) {
      expect(blogHomeView({ home_view: view })).toBe(view);
    }
  });

  it("defaults to list for a missing config or no home_view", () => {
    expect(blogHomeView(null)).toBe("list");
    expect(blogHomeView({})).toBe("list");
    expect(blogHomeView({ layout: "standard" })).toBe("list");
    expect(blogHomeView({ layout: "minimal" })).toBe("list");
  });

  it("maps the legacy layout magazine to masonry", () => {
    expect(blogHomeView({ layout: "magazine" })).toBe("masonry");
  });

  it("ignores invalid home_view values and uses the legacy fallback", () => {
    expect(blogHomeView({ home_view: "grid" })).toBe("list");
    expect(blogHomeView({ home_view: "" })).toBe("list");
    expect(blogHomeView({ home_view: "LIST" })).toBe("list");
    expect(blogHomeView({ home_view: "grid", layout: "magazine" })).toBe("masonry");
  });

  it("ignores non-string home_view values", () => {
    expect(blogHomeView({ home_view: 3 as unknown as string })).toBe("list");
    expect(blogHomeView({ home_view: null as unknown as string })).toBe("list");
  });

  it("prefers a valid home_view over the legacy layout", () => {
    expect(blogHomeView({ home_view: "index", layout: "magazine" })).toBe("index");
  });
});

describe("blogCardStyle", () => {
  it("returns minimal only for layout minimal", () => {
    expect(blogCardStyle({ layout: "minimal" })).toBe("minimal");
  });

  it("returns standard for standard, legacy magazine, unknown and missing values", () => {
    expect(blogCardStyle({ layout: "standard" })).toBe("standard");
    expect(blogCardStyle({ layout: "magazine" })).toBe("standard");
    expect(blogCardStyle({ layout: "grid" })).toBe("standard");
    expect(blogCardStyle(null)).toBe("standard");
    expect(blogCardStyle({} as BlogConfig)).toBe("standard");
  });
});

describe("blogStreamCount", () => {
  it("returns 10 only for stream_count 10", () => {
    expect(blogStreamCount({ stream_count: 10 })).toBe(10);
  });

  it("defaults to 5 for missing or invalid values", () => {
    expect(blogStreamCount(null)).toBe(5);
    expect(blogStreamCount({})).toBe(5);
    expect(blogStreamCount({ stream_count: 5 })).toBe(5);
    expect(blogStreamCount({ stream_count: 7 })).toBe(5);
    expect(blogStreamCount({ stream_count: "10" as unknown as number })).toBe(5);
  });
});
