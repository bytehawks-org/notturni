import { describe, expect, it } from "vitest";

import { MAX_MEDIA_TAGS, addMediaTag, normalizeMediaTag, sameTags } from "@/components/media/media-view";

describe("normalizeMediaTag", () => {
  it("normalizes like the API", () => {
    expect(normalizeMediaTag("  #Sea   Side ")).toBe("sea-side");
    expect(normalizeMediaTag("sea_side")).toBe("sea-side");
  });

  it("rejects empty and overlong values", () => {
    expect(normalizeMediaTag("   ")).toBeNull();
    expect(normalizeMediaTag("x".repeat(31))).toBeNull();
    expect(normalizeMediaTag("x".repeat(30))).toBe("x".repeat(30));
  });

  it("rejects characters the API refuses", () => {
    for (const raw of ["città", "a--b", "-a", "a.b"]) expect(normalizeMediaTag(raw)).toBeNull();
  });
});

describe("addMediaTag", () => {
  it("appends a new normalized tag", () => {
    expect(addMediaTag(["alpha"], " Beta ")).toEqual(["alpha", "beta"]);
  });

  it("returns the same array for a duplicate, an empty value or a full list", () => {
    const tags = ["alpha"];
    expect(addMediaTag(tags, "ALPHA")).toBe(tags);
    expect(addMediaTag(tags, "  ")).toBe(tags);
    const full = Array.from({ length: MAX_MEDIA_TAGS }, (_, i) => `t${i}`);
    expect(addMediaTag(full, "extra")).toBe(full);
  });
});

describe("sameTags", () => {
  it("compares order and content", () => {
    expect(sameTags(["a", "b"], ["a", "b"])).toBe(true);
    expect(sameTags(["a", "b"], ["b", "a"])).toBe(false);
    expect(sameTags(["a"], [])).toBe(false);
  });
});
