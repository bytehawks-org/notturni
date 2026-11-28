import Link from "next/link";
import type { ReactNode } from "react";

import { FilterChip } from "@/components/ui/Pill";

/** Building blocks shared by the public index pages (Bibliografia, Media, Link, Mappa). */

const FOCUS = "focus-visible:outline-2 focus-visible:outline-primary";

/** One bar for all the filters and sort controls of a page. */
export function PublicToolbar({ children }: { children: ReactNode }) {
  return <div className="mt-6 flex flex-col gap-1 border-y border-border py-1.5 md:flex-row md:flex-wrap md:items-center md:justify-between md:gap-6">{children}</div>;
}

export function PublicFilterGroup({ label, children }: { label: string; children: ReactNode }) {
  return (
    <nav aria-label={label} className="flex flex-wrap items-center gap-x-1.5">
      {children}
    </nav>
  );
}

/** URL-based filter: the link gives the 44px touch target, the chip gives the look. */
export function PublicFilterLink({ href, active, children }: { href: string; active: boolean; children: ReactNode }) {
  return (
    <Link href={href} aria-current={active ? "true" : undefined} className={`inline-flex min-h-11 min-w-11 items-center justify-center rounded-md no-underline ${FOCUS}`}>
      <FilterChip active={active}>{children}</FilterChip>
    </Link>
  );
}

export function PublicEmptyState({ children }: { children: ReactNode }) {
  return <p className="mt-6 rounded-[10px] border border-dashed border-border px-5 py-12 text-center text-sm text-muted">{children}</p>;
}
