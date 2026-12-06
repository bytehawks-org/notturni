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

/**
 * Collapsible wrapper for the filter area (search form, toolbar). Native <details>:
 * works without JavaScript and is keyboard accessible. `open` is decided on the
 * server: open when a filter is active, so the applied filters stay visible.
 * The pager is rendered outside this wrapper.
 */
export function PublicFilterDisclosure({ label, activeCount, open, children }: { label: string; activeCount: number; open: boolean; children: ReactNode }) {
  return (
    <details open={open} className="group mt-6">
      <summary className={`flex min-h-11 cursor-pointer list-none items-center justify-between gap-3 rounded-md border border-border px-4 text-[15px] font-semibold text-foreground [&::-webkit-details-marker]:hidden ${FOCUS}`}>
        <span className="flex items-center gap-2">
          {label}
          {activeCount > 0 && (
            <span className="inline-flex min-w-6 items-center justify-center rounded-full bg-primary px-2 text-[12px] tabular-nums text-background">{activeCount}</span>
          )}
        </span>
        <svg aria-hidden="true" focusable="false" viewBox="0 0 16 16" width="16" height="16" className="shrink-0 transition-transform group-open:rotate-180">
          <path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </summary>
      <div className="mt-3">{children}</div>
    </details>
  );
}

export function PublicEmptyState({ children }: { children: ReactNode }) {
  return <p className="mt-6 rounded-[10px] border border-dashed border-border px-5 py-12 text-center text-sm text-muted">{children}</p>;
}
