/** Block model of the visual builder (`layouts` module): catalog of the block types, the default
 * layouts and the pure editing operations used by the builder. The backend validates the same
 * rules in `modules/layouts/src/model.rs`: keep the two in step. */

import type { LayoutBlock, LayoutOwner, PageLayout } from "@/lib/types";

/** Most blocks in a layout (columns children included), in `main` and in `aside`. */
export const MAX_BLOCKS = 40;
export const MAX_MAIN = 30;
export const MAX_ASIDE = 15;
export const MAX_COLUMN_BLOCKS = 10;
export const MAX_TEXT = 20000;

export const SPACE_VIEWS = ["list", "masonry", "featured", "index", "stream"] as const;
export const PLATFORM_VIEWS = ["list", "masonry", "featured", "index"] as const;

export type Region = "main" | "aside";

/** Pages with a layout, per owner: the same lists as `SPACE_PAGES` and `PLATFORM_PAGES` in the
 * backend. Every page but `home` holds one `content` block (the page's own content). */
export const SPACE_PAGES = ["home", "category", "newsletter"] as const;
export const PLATFORM_PAGES = ["home", "blogs", "users", "tag", "category", "newsletter"] as const;
export type LayoutPage = (typeof PLATFORM_PAGES)[number];

export function pagesFor(owner: LayoutOwner): readonly LayoutPage[] {
  return owner === "space" ? SPACE_PAGES : PLATFORM_PAGES;
}

/** Block types with an email rendering: the only ones of the `newsletter` page (no side column). */
export const EMAIL_TYPES = ["content", "text", "image", "button", "divider", "posts"];

/** A block type: who can use it, where, and its starting options. */
export interface BlockType {
  type: string;
  owners: readonly LayoutOwner[];
  /** Only at the top level of `main` (not in `aside`, not inside `columns`). */
  mainOnly?: boolean;
  /** At most one per layout. */
  single?: boolean;
  /** Only in the pages other than `home` (the `content` block). */
  notHome?: boolean;
  defaults: Omit<LayoutBlock, "id" | "type">;
}

const BOTH: readonly LayoutOwner[] = ["space", "platform"];

export const BLOCK_TYPES: readonly BlockType[] = [
  { type: "content", owners: BOTH, mainOnly: true, single: true, notHome: true, defaults: {} },
  { type: "identity", owners: ["space"], defaults: { cover: true } },
  { type: "index", owners: ["space"], defaults: {} },
  { type: "manifesto", owners: ["platform"], defaults: {} },
  { type: "text", owners: BOTH, defaults: { markdown: "" } },
  { type: "posts", owners: BOTH, defaults: { view: "list", limit: 10, filterable: false } },
  { type: "feed", owners: ["platform"], mainOnly: true, single: true, defaults: { limit: 20 } },
  { type: "trending", owners: ["platform"], defaults: { limit: 8 } },
  { type: "categories", owners: ["space"], defaults: {} },
  { type: "image", owners: BOTH, defaults: { url: "", alt: "" } },
  { type: "button", owners: BOTH, defaults: { label: "", url: "", style: "primary" } },
  { type: "columns", owners: BOTH, mainOnly: true, defaults: { columns: [[], []] } },
  { type: "newsletter", owners: BOTH, defaults: {} },
  { type: "blogs", owners: ["platform"], defaults: { limit: 6 } },
  { type: "start", owners: ["platform"], defaults: {} },
  { type: "archive", owners: ["space"], defaults: {} },
  { type: "about", owners: ["space"], defaults: {} },
  { type: "publications", owners: ["space"], defaults: {} },
  { type: "divider", owners: BOTH, defaults: {} },
];

export function blockType(type: string): BlockType | undefined {
  return BLOCK_TYPES.find((b) => b.type === type);
}

/** Whether a block type exists in `page` (independently of where it goes). */
export function inPage(def: BlockType, page: LayoutPage): boolean {
  if (page === "newsletter") return EMAIL_TYPES.includes(def.type);
  return page !== "home" || !def.notHome;
}

/** Types that can be added in a place of a layout of `owner`. */
export function typesFor(owner: LayoutOwner, place: Region | "column", page: LayoutPage = "home"): BlockType[] {
  if (page === "newsletter" && place === "aside") return [];
  return BLOCK_TYPES.filter((b) => b.owners.includes(owner) && (place === "main" || !b.mainOnly) && inPage(b, page));
}

/** Every block of the layout, columns children included. */
export function allBlocks(layout: PageLayout): LayoutBlock[] {
  const out: LayoutBlock[] = [];
  const walk = (list: LayoutBlock[]) => {
    for (const b of list) {
      out.push(b);
      for (const col of b.columns ?? []) walk(col);
    }
  };
  walk(layout.main);
  walk(layout.aside);
  return out;
}

/** A new id, unique in the layout: `{type}-{n}`. */
export function newId(layout: PageLayout, type: string): string {
  const used = new Set(allBlocks(layout).map((b) => b.id));
  const base = type.replace(/[^a-z0-9_-]/g, "").slice(0, 30) || "block";
  for (let n = 1; ; n++) {
    const id = `${base}-${n}`;
    if (!used.has(id)) return id;
  }
}

/** A new block of `type` with its default options (deep copy). */
export function newBlock(layout: PageLayout, type: string): LayoutBlock {
  const def = blockType(type);
  const defaults = structuredClone(def?.defaults ?? {});
  return { id: newId(layout, type), type, ...defaults };
}

/** Why a block cannot be added (i18n key of `Layouts.limits`), or null. */
export function cannotAdd(
  layout: PageLayout,
  type: string,
  region: Region,
  column?: LayoutBlock[],
  page: LayoutPage = "home",
): string | null {
  const def = blockType(type);
  if (!def) return "unknown";
  if (!inPage(def, page) || (page === "newsletter" && region === "aside")) return "place";
  if (allBlocks(layout).length >= MAX_BLOCKS) return "total";
  if (column) {
    if (def.mainOnly) return "place";
    if (column.length >= MAX_COLUMN_BLOCKS) return "column";
    return null;
  }
  if (def.mainOnly && region !== "main") return "place";
  if (def.single && allBlocks(layout).some((b) => b.type === type)) return "single";
  if (region === "main" && layout.main.length >= MAX_MAIN) return "region";
  if (region === "aside" && layout.aside.length >= MAX_ASIDE) return "region";
  return null;
}

/** Moves the item at `from` to `to` (clamped), returning a new list. */
export function move<T>(list: readonly T[], from: number, to: number): T[] {
  const out = [...list];
  if (from < 0 || from >= out.length) return out;
  const [item] = out.splice(from, 1);
  out.splice(Math.max(0, Math.min(to, out.length)), 0, item);
  return out;
}

/** Replaces the block `id` (anywhere, also inside columns) with `next`, or removes it when `next` is null. */
export function replaceBlock(layout: PageLayout, id: string, next: LayoutBlock | null): PageLayout {
  const walk = (list: LayoutBlock[]): LayoutBlock[] =>
    list.flatMap((b) => {
      if (b.id === id) return next ? [next] : [];
      return b.columns ? [{ ...b, columns: b.columns.map(walk) }] : [b];
    });
  return { main: walk(layout.main), aside: walk(layout.aside) };
}

/** Copy of a block with new ids (children included), to duplicate it. */
export function cloneBlock(layout: PageLayout, block: LayoutBlock): LayoutBlock {
  const taken = { main: [...layout.main], aside: [...layout.aside] };
  const copy = (b: LayoutBlock): LayoutBlock => {
    const id = newId(taken, b.type);
    const out: LayoutBlock = { ...structuredClone(b), id };
    taken.aside.push(out);
    if (b.columns) out.columns = b.columns.map((col) => col.map(copy));
    return out;
  };
  return copy(block);
}

/** The layout that reproduces the default page, as the starting point of the builder. */
export function defaultLayout(owner: LayoutOwner, page: LayoutPage = "home"): PageLayout {
  if (page === "newsletter") return { main: [{ id: "content-1", type: "content" }], aside: [] };
  if (page === "category" && owner === "space") {
    return {
      main: [
        { id: "identity-1", type: "identity", cover: true },
        { id: "categories-1", type: "categories" },
        { id: "content-1", type: "content" },
      ],
      aside: [
        { id: "archive-1", type: "archive" },
        { id: "about-1", type: "about" },
      ],
    };
  }
  if (page === "category") {
    return { main: [{ id: "trending-1", type: "trending", limit: 8 }, { id: "content-1", type: "content" }], aside: [{ id: "start-1", type: "start" }] };
  }
  if (page !== "home") return { main: [{ id: "content-1", type: "content" }], aside: [] };
  if (owner === "space") {
    return {
      main: [
        { id: "identity-1", type: "identity", cover: true },
        { id: "categories-1", type: "categories" },
        { id: "posts-1", type: "posts", view: "list", limit: 20, filterable: true },
      ],
      aside: [
        { id: "publications-1", type: "publications" },
        { id: "archive-1", type: "archive" },
        { id: "about-1", type: "about" },
        { id: "newsletter-1", type: "newsletter" },
      ],
    };
  }
  return {
    main: [
      { id: "manifesto-1", type: "manifesto" },
      { id: "trending-1", type: "trending", limit: 8 },
      { id: "feed-1", type: "feed", limit: 20 },
    ],
    aside: [
      { id: "blogs-1", type: "blogs", limit: 6 },
      { id: "start-1", type: "start" },
      { id: "newsletter-1", type: "newsletter" },
    ],
  };
}

/** Client-side check before saving (the backend validates everything again): the first problem
 * as an i18n key of `Layouts.errors`, with the id of the block. */
export function checkLayout(layout: PageLayout, page: LayoutPage = "home"): { key: string; block?: string } | null {
  if (layout.main.length === 0) return { key: "emptyMain" };
  if (page !== "home" && !layout.main.some((b) => b.type === "content")) return { key: "contentRequired" };
  for (const b of allBlocks(layout)) {
    if (b.type === "text" && !b.markdown?.trim()) return { key: "textRequired", block: b.id };
    if (b.type === "text" && (b.markdown?.length ?? 0) > MAX_TEXT) return { key: "textTooLong", block: b.id };
    if (b.type === "image" && !validUrl(b.url)) return { key: "urlInvalid", block: b.id };
    if (b.type === "button" && (!b.label?.trim() || !validUrl(b.url))) return { key: "buttonInvalid", block: b.id };
    if (b.link && !validUrl(b.link)) return { key: "urlInvalid", block: b.id };
  }
  return null;
}

/** Same rule as the backend: http(s), mailto, or a path starting with a single `/`. */
export function validUrl(url: string | undefined): boolean {
  if (!url) return false;
  const u = url.trim();
  if (/\s/.test(u)) return false;
  const lower = u.toLowerCase();
  return (
    lower.startsWith("https://") ||
    lower.startsWith("http://") ||
    lower.startsWith("mailto:") ||
    (u.startsWith("/") && !u.startsWith("//"))
  );
}

/** Applies the `filterable` choice: the URL filters of the page (`?tag=`, `?category=`) replace the
 * fixed ones of a block only when it is filterable. */
export function postFilters(
  block: LayoutBlock,
  query: { tag?: string; category?: string },
): { tag?: string; category?: string } {
  if (block.filterable && (query.tag || query.category)) return { tag: query.tag, category: query.category };
  return { tag: block.tag, category: block.category };
}

/** A list of blocks in the layout: a region, or one column of a `columns` block (`col:{id}:{n}`). */
export type ListPath = Region | `col:${string}:${number}`;

export function listAt(layout: PageLayout, path: ListPath): LayoutBlock[] {
  if (path === "main" || path === "aside") return layout[path];
  const [, id, n] = path.split(":");
  const block = allBlocks(layout).find((b) => b.id === id);
  return block?.columns?.[Number(n)] ?? [];
}

/** The layout with the list at `path` replaced. */
export function withList(layout: PageLayout, path: ListPath, list: LayoutBlock[]): PageLayout {
  if (path === "main" || path === "aside") return { ...layout, [path]: list };
  const [, id, n] = path.split(":");
  const block = allBlocks(layout).find((b) => b.id === id);
  if (!block?.columns) return layout;
  const columns = block.columns.map((col, i) => (i === Number(n) ? list : col));
  return replaceBlock(layout, id, { ...block, columns });
}

/** Sets the number of columns of a `columns` block (2 or 3); the blocks of a removed column move to the last one kept. */
export function resizeColumns(block: LayoutBlock, count: 2 | 3): LayoutBlock {
  const cols = block.columns ?? [[], []];
  if (cols.length === count) return block;
  if (count === 3) return { ...block, columns: [...cols, []] };
  return { ...block, columns: [cols[0], [...cols[1], ...(cols[2] ?? [])]] };
}
