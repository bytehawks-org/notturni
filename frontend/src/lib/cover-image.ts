/** Blog cover image formats (API: `cover_image_format`). */
export const COVER_IMAGE_FORMATS = ["panoramic", "standard", "tall"] as const;
export type CoverImageFormat = (typeof COVER_IMAGE_FORMATS)[number];

/** Aspect ratios per format: the first under `sm` (phone), the second from `sm` up.
 * The strings are complete literals, so Tailwind generates them from the source. */
const FRAME_CLASSES: Record<CoverImageFormat, string> = {
  panoramic: "aspect-[16/9] sm:aspect-[21/6]",
  standard: "aspect-[4/3] sm:aspect-[21/9]",
  tall: "aspect-square sm:aspect-[16/9]",
};

/** Maps an unknown or missing value to the default format (`panoramic`). */
export function normalizeCoverFormat(value: string | null | undefined): CoverImageFormat {
  return COVER_IMAGE_FORMATS.find((f) => f === value) ?? "panoramic";
}

/** Tailwind classes of the cover frame for the given format. */
export function coverFrameClass(format: string | null | undefined): string {
  return FRAME_CLASSES[normalizeCoverFormat(format)];
}

/** Vertical focal point as an integer 0..100. Missing or invalid: 50. */
export function normalizeCoverFocusY(value: number | null | undefined): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return 50;
  return Math.min(100, Math.max(0, Math.round(value)));
}

/** CSS `object-position` value: horizontally centered, vertically on the focal point. */
export function coverObjectPosition(focusY: number | null | undefined): string {
  return `50% ${normalizeCoverFocusY(focusY)}%`;
}
