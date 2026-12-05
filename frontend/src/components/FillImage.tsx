import type { ImgHTMLAttributes } from "react";

import { responsiveImage } from "@/lib/responsive-image";

/** Image that fills its container (`position: relative`). It replaces `next/image` with
 * `fill unoptimized`, which does not emit `srcset`. It uses the WebP variants generated at upload
 * when the URL has them (see lib/responsive-image.ts). Otherwise it is a plain `<img>`. `priority` is for
 * the image in the first screen (LCP): no lazy loading and high priority. */
export function FillImage({
  src,
  alt = "",
  sizes,
  priority = false,
  className = "",
  ...rest
}: Omit<ImgHTMLAttributes<HTMLImageElement>, "src" | "srcSet" | "loading"> & {
  src: string;
  sizes: string;
  priority?: boolean;
}) {
  const responsive = responsiveImage(src);
  return (
    // eslint-disable-next-line @next/next/no-img-element -- srcset from variants already generated, no runtime optimization
    <img
      src={src}
      alt={alt}
      srcSet={responsive?.srcSet}
      sizes={responsive ? sizes : undefined}
      loading={priority ? "eager" : "lazy"}
      fetchPriority={priority ? "high" : undefined}
      decoding="async"
      className={`absolute inset-0 h-full w-full ${className}`}
      {...rest}
    />
  );
}
