/** Formati della copertina del blog (API: `cover_image_format`). */
export const COVER_IMAGE_FORMATS = ["panoramic", "standard", "tall"] as const;
export type CoverImageFormat = (typeof COVER_IMAGE_FORMATS)[number];

/** Proporzioni per formato: la prima sotto `sm` (telefono), la seconda da `sm` in su.
 * Le stringhe sono complete e letterali, così Tailwind le genera dal sorgente. */
const FRAME_CLASSES: Record<CoverImageFormat, string> = {
  panoramic: "aspect-[16/9] sm:aspect-[21/6]",
  standard: "aspect-[4/3] sm:aspect-[21/9]",
  tall: "aspect-square sm:aspect-[16/9]",
};

/** Riporta un valore sconosciuto o mancante al formato predefinito (`panoramic`). */
export function normalizeCoverFormat(value: string | null | undefined): CoverImageFormat {
  return COVER_IMAGE_FORMATS.find((f) => f === value) ?? "panoramic";
}

/** Classi Tailwind della cornice della copertina per il formato dato. */
export function coverFrameClass(format: string | null | undefined): string {
  return FRAME_CLASSES[normalizeCoverFormat(format)];
}

/** Punto focale verticale come intero 0..100; assente o non valido: 50. */
export function normalizeCoverFocusY(value: number | null | undefined): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return 50;
  return Math.min(100, Math.max(0, Math.round(value)));
}

/** Valore CSS `object-position`: orizzontale centrato, verticale sul punto focale. */
export function coverObjectPosition(focusY: number | null | undefined): string {
  return `50% ${normalizeCoverFocusY(focusY)}%`;
}
