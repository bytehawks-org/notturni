import { describe, expect, it } from "vitest";

import { coverFrameClass, coverObjectPosition, normalizeCoverFocusY, normalizeCoverFormat } from "@/lib/cover-image";

describe("coverFrameClass", () => {
  it("maps each format to its phone ratio and its sm-and-up ratio", () => {
    expect(coverFrameClass("panoramic")).toBe("aspect-[16/9] sm:aspect-[21/6]");
    expect(coverFrameClass("standard")).toBe("aspect-[4/3] sm:aspect-[21/9]");
    expect(coverFrameClass("tall")).toBe("aspect-square sm:aspect-[16/9]");
  });

  it("falls back to panoramic for unknown or missing formats", () => {
    expect(coverFrameClass("huge")).toBe("aspect-[16/9] sm:aspect-[21/6]");
    expect(coverFrameClass(undefined)).toBe("aspect-[16/9] sm:aspect-[21/6]");
    expect(coverFrameClass(null)).toBe("aspect-[16/9] sm:aspect-[21/6]");
  });
});

describe("normalizeCoverFormat", () => {
  it("keeps the three allowed values and rejects the rest", () => {
    expect(normalizeCoverFormat("standard")).toBe("standard");
    expect(normalizeCoverFormat("")).toBe("panoramic");
  });
});

describe("normalizeCoverFocusY", () => {
  it("clamps to 0..100 and rounds to an integer", () => {
    expect(normalizeCoverFocusY(-5)).toBe(0);
    expect(normalizeCoverFocusY(140)).toBe(100);
    expect(normalizeCoverFocusY(33.6)).toBe(34);
  });

  it("uses 50 when the value is missing or not finite", () => {
    expect(normalizeCoverFocusY(undefined)).toBe(50);
    expect(normalizeCoverFocusY(null)).toBe(50);
    expect(normalizeCoverFocusY(Number.NaN)).toBe(50);
  });
});

describe("coverObjectPosition", () => {
  it("centres horizontally and applies the vertical focus", () => {
    expect(coverObjectPosition(20)).toBe("50% 20%");
    expect(coverObjectPosition(undefined)).toBe("50% 50%");
  });
});
