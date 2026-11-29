import type { ReactNode } from "react";

/** Shared heading block for the public index pages (Bibliografia, Media, Link, Mappa):
 * serif title, short description and an optional count line. */
export function PublicIndexHeader({ title, description, stats }: { title: string; description: ReactNode; stats?: ReactNode }) {
  return (
    <header className="flex flex-col gap-2">
      <h1 className="font-serif text-[30px] font-medium leading-[1.12] tracking-tight text-balance md:text-[40px]">{title}</h1>
      <p className="max-w-[68ch] text-[15px] leading-relaxed text-muted md:text-base">{description}</p>
      {stats && <p className="text-[13px] font-semibold text-foreground">{stats}</p>}
    </header>
  );
}
