/** One font for each entry of SERIF_FONTS/SANS_SERIF_FONTS (lib/types.ts), self-hosted with the packages
 * `@fontsource/*` (see app/fonts.css, imported by the root layout). No request to Google, neither at
 * build nor at runtime (no third-party font on public pages).
 * Each `.font-blog-*` class sets the CSS variable `--font-blog-*`. `BlogPageShell` decides which of the two
 * variables (headings/body) `--font-heading`/`--font-body` reads, based on
 * `typography.heading_font`/`body_font`. */

/** Font name (as saved in `blog_configs.typography`) mapped to the class that defines its variable. */
export const BLOG_FONT_CLASSES: Record<string, string> = {
  "Lora": "font-blog-lora",
  "Merriweather": "font-blog-merriweather",
  "Playfair Display": "font-blog-playfair-display",
  "Source Serif 4": "font-blog-source-serif-4",
  "Crimson Pro": "font-blog-crimson-pro",
  "Inter": "font-blog-inter",
  "Nunito Sans": "font-blog-nunito-sans",
  "Work Sans": "font-blog-work-sans",
  "Source Sans 3": "font-blog-source-sans-3",
  "Karla": "font-blog-karla",
  "JetBrains Mono": "font-blog-jetbrains-mono",
  "Fira Code": "font-blog-fira-code",
  "IBM Plex Mono": "font-blog-ibm-plex-mono",
  "Source Code Pro": "font-blog-source-code-pro",
  "Space Mono": "font-blog-space-mono",
};

/** CSS variable exposed by each class above. It points `--font-heading`/`--font-body`
 * to the chosen font, without rebuilding the whole `font-family` stack. */
export const BLOG_FONT_VARS: Record<string, string> = {
  "Lora": "--font-blog-lora",
  "Merriweather": "--font-blog-merriweather",
  "Playfair Display": "--font-blog-playfair-display",
  "Source Serif 4": "--font-blog-source-serif-4",
  "Crimson Pro": "--font-blog-crimson-pro",
  "Inter": "--font-blog-inter",
  "Nunito Sans": "--font-blog-nunito-sans",
  "Work Sans": "--font-blog-work-sans",
  "Source Sans 3": "--font-blog-source-sans-3",
  "Karla": "--font-blog-karla",
  "JetBrains Mono": "--font-blog-jetbrains-mono",
  "Fira Code": "--font-blog-fira-code",
  "IBM Plex Mono": "--font-blog-ibm-plex-mono",
  "Source Code Pro": "--font-blog-source-code-pro",
  "Space Mono": "--font-blog-space-mono",
};

/** All font classes together, to apply once on the container of each public blog page.
 * It makes all `--font-blog-*` variables available. Then `BlogPageShell` picks the active one. */
export const ALL_BLOG_FONT_CLASSES = Object.values(BLOG_FONT_CLASSES).join(" ");
