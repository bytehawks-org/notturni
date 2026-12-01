import { describe, expect, it } from "vitest";

import { IDENTITY, centeredCrop, editPayload, isEditable, normalizeCrop, rotatedSize, turn } from "./image-edit-geometry";

describe("isEditable", () => {
  it("accepts stored raster images and rejects GIF and imported rows", () => {
    expect(["image/png", "image/jpeg", "image/webp"].every((content_type) => isEditable({ content_type }))).toBe(true);
    expect(isEditable({ content_type: "image/gif" })).toBe(false);
    expect(isEditable({ content_type: "" })).toBe(false);
  });
});

describe("turn", () => {
  it("adds and removes 90 degrees", () => {
    expect(turn(IDENTITY, "right").rotate).toBe(90);
    expect(turn(IDENTITY, "left").rotate).toBe(270);
    expect(turn(turn(IDENTITY, "right"), "left")).toEqual(IDENTITY);
  });

  it("swaps the flip axis, because the API rotates before it flips", () => {
    expect(turn({ ...IDENTITY, flipHorizontal: true }, "right")).toEqual({ rotate: 90, flipHorizontal: false, flipVertical: true });
  });
});

describe("rotatedSize and centeredCrop", () => {
  it("swaps the sides for a quarter turn only", () => {
    expect(rotatedSize(40, 20, 90)).toEqual({ width: 20, height: 40 });
    expect(rotatedSize(40, 20, 180)).toEqual({ width: 40, height: 20 });
  });

  it("centres the largest area with the requested pixel ratio", () => {
    expect(centeredCrop(200, 100, 1)).toEqual({ x: 0.25, y: 0, width: 0.5, height: 1 });
    expect(centeredCrop(100, 200, 1)).toEqual({ x: 0, y: 0.25, width: 1, height: 0.5 });
    expect(centeredCrop(100, 200, undefined, 0.5)).toEqual({ x: 0.25, y: 0.25, width: 0.5, height: 0.5 });
  });
});

describe("normalizeCrop", () => {
  it("keeps the area inside the image", () => {
    expect(normalizeCrop({ x: 0.7, y: -0.1, width: 0.5, height: 0.5 })).toEqual({ x: 0.7, y: 0, width: 0.3, height: 0.5 });
  });

  it("drops an empty area and a full area", () => {
    expect(normalizeCrop({ x: 0, y: 0, width: 0, height: 1 })).toBeUndefined();
    expect(normalizeCrop({ x: 0, y: 0, width: 1, height: 1 })).toBeUndefined();
  });
});

describe("editPayload", () => {
  it("is null without an effective operation, also for the cover", () => {
    expect(editPayload(IDENTITY, null, true)).toBeNull();
  });

  it("sends only the effective operations", () => {
    expect(editPayload({ ...IDENTITY, rotate: 90 }, null)).toEqual({ rotate: 90 });
    expect(editPayload({ ...IDENTITY, flipVertical: true }, { x: 0, y: 0, width: 0.5, height: 1 }, true)).toEqual({
      flip_vertical: true,
      crop: { x: 0, y: 0, width: 0.5, height: 1 },
      use_as_cover: true,
    });
  });
});
