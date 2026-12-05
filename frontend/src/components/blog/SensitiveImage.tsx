import { FillImage } from "@/components/FillImage";
import { ExpandIcon } from "@/components/editor/icons";

/**
 * A public cover image (blog or post). It uses the same CSS label-to-checkbox
 * trick as sensitive images in the post body (see
 * lib/markdown.ts::wrapSensitiveImages), and the matching expand button for the
 * Lightbox (Refinement #1, components/Lightbox.tsx). Never use a <div> in place
 * of the <label>, because the click would not reach the checkbox.
 * This component has no JS. LightboxProvider handles the button click through
 * global delegation (`.lightbox-expand-btn`/`data-lightbox-src`). The component
 * stays server-safe and usable from a Server Component.
 */
export function SensitiveImage({
  src,
  alt = "",
  sensitive,
  className,
  revealLabel,
  sensitiveLabel,
  expandLabel = "Ingrandisci",
  priority = false,
  sizes = "(min-width: 768px) 1184px, 100vw",
  objectPosition,
}: {
  src: string;
  alt?: string;
  sensitive: boolean;
  className: string;
  revealLabel: string;
  sensitiveLabel: string;
  expandLabel?: string;
  /** Cover in the first screen (LCP): loads immediately with high priority. */
  priority?: boolean;
  /** Rendering width for the browser. The browser picks the variant from the `srcset`. */
  sizes?: string;
  /** CSS `object-position` value of the image (for example, the focal point of the cover). */
  objectPosition?: string;
}) {
  // Set a style only when needed, so images without a position stay unchanged.
  const style = objectPosition ? { objectPosition } : undefined;
  if (!sensitive) {
    return (
      <div className={`relative ${className}`}>
        <FillImage
          src={src}
          // With an empty `alt`, the image would be presentational. Combined with
          // `role="button"`, that would break the axe rule `presentation-role-conflict`.
          // The `expandLabel` fallback gives the keyboard control an accessible name,
          // without a separate `aria-label`.
          alt={alt || expandLabel}
          data-lightbox="1"
          tabIndex={0}
          role="button"
          sizes={sizes}
          priority={priority}
          className="object-cover"
          style={style}
        />
      </div>
    );
  }
  return (
    <label className={`sensitive-image-wrapper ${className}`}>
      <input type="checkbox" className="sensitive-image-toggle" aria-label={revealLabel} />
      <FillImage src={src} alt={alt} sizes={sizes} priority={priority} className="object-cover" style={style} />
      <span className="sensitive-image-overlay">{sensitiveLabel}</span>
      <button type="button" className="lightbox-expand-btn" data-lightbox-src={src} data-lightbox-alt={alt} aria-label={expandLabel}>
        <ExpandIcon />
      </button>
    </label>
  );
}
