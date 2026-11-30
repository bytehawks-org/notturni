import type { MediaCrop, MediaEditPayload } from "@/lib/types";

/** Rotation and flips of the editor, in the order of the API: rotate (clockwise), then flip. */
export interface Transform {
  rotate: 0 | 90 | 180 | 270;
  flipHorizontal: boolean;
  flipVertical: boolean;
}

export const IDENTITY: Transform = { rotate: 0, flipHorizontal: false, flipVertical: false };

/** Raster formats the edit endpoint accepts. Imported rows have no content type. */
const EDITABLE_TYPES = new Set(["image/png", "image/jpeg", "image/webp"]);

/** False for GIF and for imported rows without a stored file. The API checks again. */
export function isEditable(media: { content_type: string }): boolean {
  return EDITABLE_TYPES.has(media.content_type);
}

/**
 * Turns the displayed image by 90 degrees. The API rotates before it flips, so a turn after a
 * single flip swaps the flip axis.
 */
export function turn(t: Transform, direction: "left" | "right"): Transform {
  const rotate = ((t.rotate + (direction === "right" ? 90 : 270)) % 360) as Transform["rotate"];
  return { rotate, flipHorizontal: t.flipVertical, flipVertical: t.flipHorizontal };
}

/** Size of the image after the rotation. */
export function rotatedSize(width: number, height: number, rotate: Transform["rotate"]): { width: number; height: number } {
  return rotate === 90 || rotate === 270 ? { width: height, height: width } : { width, height };
}

/**
 * Largest centred area with the pixel ratio `aspect` inside a `width` x `height` image, scaled by
 * `scale`. Without `aspect` the area keeps the ratio of the image.
 */
export function centeredCrop(width: number, height: number, aspect?: number, scale = 1): MediaCrop {
  const ratio = aspect === undefined ? 1 : aspect / (width / height);
  const w = Math.min(1, ratio) * scale;
  const h = Math.min(1, 1 / ratio) * scale;
  return { x: (1 - w) / 2, y: (1 - h) / 2, width: w, height: h };
}

const round = (n: number) => Math.round(n * 1e6) / 1e6;
const clamp = (n: number, max: number) => Math.min(Math.max(n, 0), max);

/** Keeps the area inside the image. `undefined` when it is empty or covers the whole image. */
export function normalizeCrop(crop: MediaCrop): MediaCrop | undefined {
  const x = round(clamp(crop.x, 1));
  const y = round(clamp(crop.y, 1));
  const width = clamp(round(crop.width), round(1 - x));
  const height = clamp(round(crop.height), round(1 - y));
  if (!(width > 0 && height > 0)) return undefined;
  if (x === 0 && y === 0 && width === 1 && height === 1) return undefined;
  return { x, y, width, height };
}

/** Request body with only the effective operations. `null` when the image would not change. */
export function editPayload(t: Transform, crop: MediaCrop | null, useAsCover = false): MediaEditPayload | null {
  const area = crop ? normalizeCrop(crop) : undefined;
  const operations: MediaEditPayload = {
    ...(t.rotate !== 0 && { rotate: t.rotate }),
    ...(t.flipHorizontal && { flip_horizontal: true }),
    ...(t.flipVertical && { flip_vertical: true }),
    ...(area && { crop: area }),
  };
  if (Object.keys(operations).length === 0) return null;
  return useAsCover ? { ...operations, use_as_cover: true } : operations;
}
