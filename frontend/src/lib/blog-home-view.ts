import type { BlogConfig } from "@/lib/types";

/** Valid values of `home_view`: the five views of the space home page. */
export const HOME_VIEWS = ["list", "masonry", "stream", "featured", "index"] as const;
export type HomeView = (typeof HOME_VIEWS)[number];

/** Home view of the space (`blog_configs.config.home_view`). A missing or invalid
 * value falls back to a backward-compatible view: the legacy `layout: "magazine"`
 * maps to `masonry`, every other case to `list`. Spaces saved before this key
 * therefore keep their look. */
export function blogHomeView(config: BlogConfig | null): HomeView {
  const value = config?.home_view;
  if (typeof value === "string" && (HOME_VIEWS as readonly string[]).includes(value)) {
    return value as HomeView;
  }
  return config?.layout === "magazine" ? "masonry" : "list";
}

/** Card style of the `list` view: `minimal` for `layout: "minimal"`. Any other
 * value (including the legacy `magazine`) gives `standard`. */
export function blogCardStyle(config: BlogConfig | null): "standard" | "minimal" {
  return config?.layout === "minimal" ? "minimal" : "standard";
}

/** Number of full articles in the `stream` view: 5 or 10. Default 5. */
export function blogStreamCount(config: BlogConfig | null): 5 | 10 {
  return config?.stream_count === 10 ? 10 : 5;
}
