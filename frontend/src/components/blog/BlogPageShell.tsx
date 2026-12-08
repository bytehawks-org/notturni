import type { CSSProperties, ReactNode } from "react";

import { SiteFooter } from "@/components/shell/SiteFooter";
import { BLOG_FONT_CLASSES, BLOG_FONT_VARS } from "@/lib/blog-fonts";
import type { BlogConfig } from "@/lib/types";

/** Copy of `DEFAULT_BLOG_CONFIG.palette`/`typography`.
 * A blog that was never customized must stay identical to the platform shell,
 * so the default palette and fonts are not injected. */
const DEFAULT_PALETTE: Record<string, string> = {
  background: "#fbf9f6",
  foreground: "#2b2a28",
  primary: "#3e6259",
  muted: "#a8a29a",
  border: "#e7e2da",
};
const DEFAULT_HEADING_FONT = "Lora";
const DEFAULT_BODY_FONT = "Source Sans 3";
const DEFAULT_MONOSPACE_FONT = "JetBrains Mono";

const PALETTE_VARS: Record<string, string> = {
  background: "--background",
  surface: "--surface",
  foreground: "--foreground",
  primary: "--primary",
  muted: "--muted",
  border: "--border-color",
};

const HEX_RE = /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i;

/** CSS variables derived from `blog_configs.palette` (mockup 3f). Returns
 * `null` if the blog uses the default palette and has no dark variant.
 * The light palette applies in light theme. `palette_dark` (if present) is
 * exposed as `--blog-dark-*` and applied in dark theme by the CSS
 * `.blog-palette` rule in globals.css. Otherwise the platform dark palette applies. */
export function paletteStyle(config: BlogConfig | null): CSSProperties | null {
  const palette = config?.palette;
  const dark = config?.palette_dark;
  // The backend validator accepts non-string values in the palette. It ignores them
  // silently instead of rejecting them (see
  // app/domain/blog_config.py::validate_blog_config). An unconditional `v.toLowerCase()`
  // below would crash the rendering of the whole public blog page on such a value (for example `null`).
  const lightIsDefault =
    !palette ||
    Object.entries(palette).every(
      ([k, v]) => typeof v === "string" && DEFAULT_PALETTE[k]?.toLowerCase() === v.toLowerCase()
    );
  if (lightIsDefault && !dark) return null;
  const style: Record<string, string> = {};
  if (palette && !lightIsDefault) {
    for (const [key, value] of Object.entries(palette)) {
      const cssVar = PALETTE_VARS[key];
      if (cssVar && HEX_RE.test(value)) style[cssVar] = value;
    }
    if (style["--background"] && !style["--surface"]) style["--surface"] = style["--background"];
  }
  if (dark) {
    for (const [key, value] of Object.entries(dark)) {
      if (PALETTE_VARS[key] && HEX_RE.test(value)) style[`--blog-dark-${key}`] = value;
    }
    if (style["--blog-dark-background"] && !style["--blog-dark-surface"]) style["--blog-dark-surface"] = style["--blog-dark-background"];
  }
  return style as CSSProperties;
}

/** Valid `typography.body_size` (mockup 2e): 17, 18 or 19px. The default body size is 18. */
export function blogBodySize(config: BlogConfig | null): string {
  const value = config?.typography?.body_size;
  return typeof value === "string" && ["17", "18", "19"].includes(value) ? value : "18";
}

/** Valid `typography.measure`: a narrow or a normal reading column. */
export function blogMeasure(config: BlogConfig | null): "narrow" | "normal" {
  return config?.typography?.measure === "narrow" ? "narrow" : "normal";
}

/** Blog `layout` (mockup 3f, `AppearanceTab`). It sets the feed layout:
 * standard = rows, magazine = grid with cover, minimal =
 * compact list without cover. See `FeedPostCard`. */
export function blogLayout(config: BlogConfig | null): "standard" | "magazine" | "minimal" {
  const value = config?.layout;
  return value === "magazine" || value === "minimal" ? value : "standard";
}

export { HOME_VIEWS, blogCardStyle, blogHomeView, blogStreamCount, type HomeView } from "@/lib/blog-home-view";

/** Heading, body and monospace fonts (mockup 2e) as CSS variables
 * `--font-heading`/`--font-body`/`--font-monospace`. They point to the chosen font
 * from the curated set (`SERIF_FONTS`/`SANS_SERIF_FONTS`/`MONOSPACE_FONTS`,
 * self-hosted by `lib/blog-fonts.ts`). The function also returns the class that
 * makes these variables available. Returns `null` if the blog uses the platform
 * default fonts (no extra class or variable to load). */
function typographyStyle(config: BlogConfig | null): { style: CSSProperties; className: string } | null {
  const typography = config?.typography ?? {};
  const headingFont = typeof typography.heading_font === "string" ? typography.heading_font : DEFAULT_HEADING_FONT;
  const bodyFont = typeof typography.body_font === "string" ? typography.body_font : DEFAULT_BODY_FONT;
  const monospaceFont = typeof typography.monospace_font === "string" ? typography.monospace_font : DEFAULT_MONOSPACE_FONT;
  if (headingFont === DEFAULT_HEADING_FONT && bodyFont === DEFAULT_BODY_FONT && monospaceFont === DEFAULT_MONOSPACE_FONT) {
    return null;
  }
  const headingVar = BLOG_FONT_VARS[headingFont];
  const bodyVar = BLOG_FONT_VARS[bodyFont];
  const monospaceVar = BLOG_FONT_VARS[monospaceFont];
  const style: Record<string, string> = {};
  if (headingVar) style["--font-heading"] = `var(${headingVar})`;
  if (bodyVar) style["--font-body"] = `var(${bodyVar})`;
  if (monospaceVar) style["--font-monospace"] = `var(${monospaceVar})`;
  const className = [BLOG_FONT_CLASSES[headingFont], BLOG_FONT_CLASSES[bodyFont], BLOG_FONT_CLASSES[monospaceFont]]
    .filter(Boolean)
    .join(" ");
  return { style: style as CSSProperties, className };
}

/** Wrapper for the public pages of a blog. It applies the custom palette and
 * typography as CSS variables on the root (mockup 2e/3f). Everything inside
 * (header, feed, post) then reads the blog colors and fonts. The post page
 * reads `--blog-body-size` for the body text size. */
export function BlogPageShell({ config, children }: { config: BlogConfig | null; children: ReactNode }) {
  const palette = paletteStyle(config);
  const typography = typographyStyle(config);
  const style: Record<string, string> = {
    ...(palette as Record<string, string> | null),
    ...(typography?.style as Record<string, string> | undefined),
    "--blog-body-size": `${blogBodySize(config)}px`,
  };
  const className = ["flex flex-1 flex-col bg-background text-foreground", palette ? "blog-palette" : "", typography?.className ?? ""]
    .filter(Boolean)
    .join(" ");
  return (
    <div className={className} style={style as CSSProperties}>
      {children}
      <SiteFooter blogConfig={config} />
    </div>
  );
}
