import type { Blog, SpaceDisplayMode } from "./types";

/** Effective display mode of a Space. A blog is always `feed`. Wiki and docs use the
 * saved mode if it is one of their own (`wiki`/`docs`). Otherwise they use the default of the type (consistent
 * with `rules::resolve_display_mode` in the backend). */
export function effectiveDisplayMode(blog: Pick<Blog, "kind" | "display_mode">): SpaceDisplayMode {
  if (blog.kind === "blog") return "feed";
  if (blog.display_mode === "wiki" || blog.display_mode === "docs") return blog.display_mode;
  return blog.kind;
}
