import type { Blog, Post, SpaceDisplayMode } from "./types";

/** Effective display mode of a Space. A blog is always `feed`. Wiki and docs use the
 * saved mode if it is one of their own (`wiki`/`docs`). Otherwise they use the default of the type (consistent
 * with `rules::resolve_display_mode` in the backend). */
export function effectiveDisplayMode(blog: Pick<Blog, "kind" | "display_mode">): SpaceDisplayMode {
  if (blog.kind === "blog") return "feed";
  if (blog.display_mode === "wiki" || blog.display_mode === "docs") return blog.display_mode;
  return blog.kind;
}

/** A blog with its integrated wiki on: wiki pages live next to the articles and have their own index at
 * `/{slug}/wiki`. Wiki and docs Spaces are made of pages only, so their home is already the index. */
export function hasIntegratedWiki(blog: Pick<Blog, "kind" | "wiki_enabled"> | null | undefined): boolean {
  return !!blog && blog.kind === "blog" && !!blog.wiki_enabled;
}

/** The post is a wiki page: every post of a wiki or docs Space, and the pages of a blog's integrated wiki. */
export function isWikiPage(blog: Pick<Blog, "kind"> | null | undefined, post: Pick<Post, "content_kind">): boolean {
  return (!!blog && blog.kind !== "blog") || post.content_kind === "wiki";
}

/** Articles of a blog for its home, archive and RSS: the pages of its integrated wiki stay out of them.
 * Wiki and docs Spaces are returned unchanged. */
export function articlesOf<P extends Pick<Post, "content_kind">>(blog: Pick<Blog, "kind"> | null | undefined, posts: P[]): P[] {
  return blog && blog.kind !== "blog" ? posts : posts.filter((p) => p.content_kind !== "wiki");
}
