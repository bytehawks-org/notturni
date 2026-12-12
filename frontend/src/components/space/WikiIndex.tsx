import Link from "next/link";

import { childrenOf } from "@/lib/outline-tree";
import type { OutlineNode } from "@/lib/types";

/** Index of the wiki pages of a Space: one card per top-level page, with its direct subpages.
 * Home of wiki and docs Spaces, and `/{slug}/wiki` page of a blog with its integrated wiki. */
export function WikiIndex({ outline, basePath, emptyLabel }: { outline: OutlineNode[]; basePath: string; emptyLabel: string }) {
  const roots = childrenOf(outline, null);
  if (roots.length === 0) return <p className="py-10 text-sm text-muted">{emptyLabel}</p>;
  return (
    <div className="mt-10 grid gap-5 sm:grid-cols-2">
      {roots.map((root) => (
        <section key={root.id} className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-5 py-4">
          <h2 className="font-serif text-xl">
            <Link href={`${basePath}/${root.slug}`} className="text-foreground no-underline hover:text-primary">
              {root.title}
            </Link>
          </h2>
          <ul className="flex flex-col gap-1 text-[14px]">
            {childrenOf(outline, root.id).map((child) => (
              <li key={child.id}>
                <Link href={`${basePath}/${child.slug}`} className="text-primary no-underline hover:underline">
                  {child.title}
                </Link>
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
