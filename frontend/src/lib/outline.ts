/**
 * Operations on the index of a wiki/docs Space. The index is a flat list in reading order
 * (depth-first) with the depth of each entry. Moving, indenting and outdenting are range operations
 * (an entry with all its subpages). The parent of each entry is derived from the
 * depths. Pure functions: they return a new list, or the same list if the operation is not possible.
 */

export interface OutlineEntry {
  id: string;
  depth: number;
}

/** End (exclusive) of entry `i`, including its subpages. */
function subtreeEnd<T extends OutlineEntry>(list: T[], i: number): number {
  let j = i + 1;
  while (j < list.length && list[j].depth > list[i].depth) j++;
  return j;
}

/** Index of the previous sibling of entry `i`, if it exists. */
function previousSibling<T extends OutlineEntry>(list: T[], i: number): number | null {
  for (let k = i - 1; k >= 0; k--) {
    if (list[k].depth < list[i].depth) return null;
    if (list[k].depth === list[i].depth) return k;
  }
  return null;
}

export function moveUp<T extends OutlineEntry>(list: T[], i: number): T[] {
  const prev = previousSibling(list, i);
  if (prev === null) return list;
  const end = subtreeEnd(list, i);
  return [...list.slice(0, prev), ...list.slice(i, end), ...list.slice(prev, i), ...list.slice(end)];
}

export function moveDown<T extends OutlineEntry>(list: T[], i: number): T[] {
  const end = subtreeEnd(list, i);
  if (end >= list.length || list[end].depth !== list[i].depth) return list;
  const nextEnd = subtreeEnd(list, end);
  return [...list.slice(0, i), ...list.slice(end, nextEnd), ...list.slice(i, end), ...list.slice(nextEnd)];
}

/** The entry becomes the last child of the sibling that precedes it. */
export function indent<T extends OutlineEntry>(list: T[], i: number, maxDepth: number): T[] {
  if (previousSibling(list, i) === null) return list;
  const end = subtreeEnd(list, i);
  const depthOf = Math.max(...list.slice(i, end).map((e) => e.depth)) - list[i].depth;
  if (list[i].depth + 1 + depthOf > maxDepth) return list;
  return list.map((e, k) => (k >= i && k < end ? { ...e, depth: e.depth + 1 } : e));
}

/** The entry moves to the level of its parent, right after it. The following siblings stay under the parent. */
export function outdent<T extends OutlineEntry>(list: T[], i: number): T[] {
  const depth = list[i].depth;
  if (depth === 0) return list;
  const end = subtreeEnd(list, i);
  const moved = list.slice(i, end).map((e) => ({ ...e, depth: e.depth - 1 }));
  const rest = [...list.slice(0, i), ...list.slice(end)];
  let parent = i - 1;
  while (rest[parent].depth >= depth) parent--;
  const insertAt = subtreeEnd(rest, parent);
  return [...rest.slice(0, insertAt), ...moved, ...rest.slice(insertAt)];
}

/** `{id, parent_id}` in list order, as `PUT /blogs/{slug}/outline` requires. */
export function toItems(list: OutlineEntry[]): { id: string; parent_id: string | null }[] {
  const stack: string[] = [];
  return list.map((e) => {
    stack.length = e.depth;
    const parent = e.depth > 0 ? stack[e.depth - 1] ?? null : null;
    stack[e.depth] = e.id;
    return { id: e.id, parent_id: parent };
  });
}

/** Ids of entry `i` and all its subpages (so they are not offered as its own parent). */
export function subtreeIds(list: OutlineEntry[], i: number): Set<string> {
  return new Set(list.slice(i, subtreeEnd(list, i)).map((e) => e.id));
}
