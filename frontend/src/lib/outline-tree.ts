import type { OutlineNode } from "./types";

/** Ancestors of `id` from the root down to the direct parent (empty for a root or an unknown id). */
export function ancestorsOf(nodes: OutlineNode[], id: string): OutlineNode[] {
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const chain: OutlineNode[] = [];
  const seen = new Set<string>([id]);
  for (let cur = byId.get(id)?.parent_id; cur && !seen.has(cur); cur = byId.get(cur)?.parent_id) {
    seen.add(cur);
    const node = byId.get(cur);
    if (!node) break;
    chain.unshift(node);
  }
  return chain;
}

/** Previous and next page in reading order (depth-first), as in manuals. */
export function neighbours(nodes: OutlineNode[], id: string): { prev: OutlineNode | null; next: OutlineNode | null } {
  const i = nodes.findIndex((n) => n.id === id);
  if (i < 0) return { prev: null, next: null };
  return { prev: nodes[i - 1] ?? null, next: nodes[i + 1] ?? null };
}

/** Direct children of `id` (or the roots if `null`), in index order. */
export function childrenOf(nodes: OutlineNode[], id: string | null): OutlineNode[] {
  return nodes.filter((n) => n.parent_id === id);
}
