"use client";

import Link from "next/link";

import { useSiteName } from "@/components/SiteConfigProvider";
import { siteUrl } from "@/lib/site";

/** Minimal platform mark: the first letter of the name in a colored box. It returns to the portal
 * home from any point. In particular, it works from the top bar of a blog (BlogHeader), which otherwise
 * has no link to the platform. The URL is absolute, not `/`. With per-blog subdomain routing
 * (ROADMAP.md §3), `/` on a blog would resolve to the blog itself, not the platform. `siteUrl()`
 * (runtime, see lib/site.ts) is correct in both cases. It is a Client Component because the name comes
 * from the context (`/admin/seo` or `NOCT_SITE_NAME`). */
export function PlatformMark({ className = "" }: { className?: string }) {
  const name = useSiteName();
  return (
    <Link
      href={siteUrl()}
      aria-label={name}
      title={name}
      className={`grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-primary font-serif text-[15px] font-semibold text-background no-underline ${className}`}
    >
      {name.charAt(0).toUpperCase()}
    </Link>
  );
}
