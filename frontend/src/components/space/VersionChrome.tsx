import Link from "next/link";

import type { DocVersion } from "@/lib/types";

/** Version selector of a wiki/docs Space: the current pages and the read-only versions. No JavaScript
 * (`<details>`). Renders nothing when the Space has no versions. */
export function VersionSelect({
  versions,
  current,
  currentHref,
  hrefFor,
  labels,
}: {
  versions: DocVersion[];
  /** Slug of the version on screen; `null` for the current pages. */
  current: string | null;
  currentHref: string;
  hrefFor: (version: string) => string;
  labels: { title: string; latest: string };
}) {
  if (versions.length === 0) return null;
  const shown = current ? (versions.find((v) => v.slug === current)?.label ?? current) : labels.latest;
  return (
    <details className="relative mb-4 text-sm">
      <summary className="inline-flex cursor-pointer list-none items-center gap-2 rounded-lg border border-border bg-surface px-3 py-1.5 [&::-webkit-details-marker]:hidden">
        <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{labels.title}</span>
        <span className="font-medium text-foreground">{shown}</span>
        <span aria-hidden="true" className="text-muted">▾</span>
      </summary>
      <ul className="absolute z-20 mt-1 flex min-w-48 flex-col rounded-lg border border-border bg-surface py-1 shadow-soft">
        <li>
          <Link href={currentHref} aria-current={current === null ? "page" : undefined} className="block px-3 py-1.5 text-foreground no-underline hover:bg-background">
            {labels.latest}
          </Link>
        </li>
        {versions.map((v) => (
          <li key={v.slug}>
            <Link
              href={hrefFor(v.slug)}
              aria-current={current === v.slug ? "page" : undefined}
              className="block px-3 py-1.5 text-foreground no-underline hover:bg-background"
            >
              {v.label}
              <span className="ml-2 font-mono text-xs text-muted">{v.slug}</span>
            </Link>
          </li>
        ))}
      </ul>
    </details>
  );
}

/** Notice on top of a page of an old version, with the link to the current one. */
export function VersionBanner({ text, linkLabel, href }: { text: string; linkLabel: string; href: string }) {
  return (
    <p role="note" className="mb-6 rounded-xl border border-border bg-surface px-4 py-3 text-sm text-muted">
      {text}{" "}
      <Link href={href} className="font-medium text-primary no-underline hover:underline">
        {linkLabel}
      </Link>
    </p>
  );
}
