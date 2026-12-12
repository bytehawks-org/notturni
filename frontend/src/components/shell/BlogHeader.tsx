import { getTranslations } from "next-intl/server";
import Link from "next/link";
import type { ReactNode } from "react";

import { SearchTrigger } from "@/components/SearchTrigger";
import { getActiveModules } from "@/lib/server-api";

import { PlatformMark } from "./PlatformMark";

export interface BlogNavProps {
  /** Blog slug. It sets the scope of the search opened from the "search" item. */
  blogSlug: string;
  /** Prefix for internal blog links. It is `/{slug}` if the page is reached
   * path-based. It is an empty string if the page is reached through its own subdomain.
   * See `src/lib/blog-path.ts::blogBasePath`. Each caller computes it from its own
   * `params` and host. BlogHeader does not derive it, so it stays a Server Component
   * and does not need to read the Host header several times. */
  basePath: string;
  /** Href of the blog home (`links.homeHref` from `blogLinks`). If omitted: `basePath || "/"`. It differs from
   * `basePath` only for the primary blog in solo mode. Its home is `/`, even though its subpages live under `/{slug}`. */
  homeHref?: string;
  name: string;
  current: "posts" | "wiki" | "publications" | "bibliography" | "media" | "links" | "map" | "search";
  hasPublications?: boolean;
  /** "Wiki" item (`/{slug}/wiki`): a blog with its integrated wiki (see `hasIntegratedWiki`). */
  hasWiki?: boolean;
  /** "Map" item (`/{slug}/mappa`). Shown only if the owner enabled the public map. */
  hasMap?: boolean;
  /** "Bibliography" item (`/{slug}/bibliografia`). Default true. Hidden if the owner disabled it. */
  hasBibliography?: boolean;
  /** "Media" item (`/{slug}/media`). Default true. Hidden if the owner disabled it. */
  hasMedia?: boolean;
  /** "Links" item (`/{slug}/link`). Default true. Hidden if the owner disabled it. */
  hasLinks?: boolean;
  actions?: ReactNode;
}

/**
 * Public blog header (mockup 1a/2a/3f): name plus secondary nav. On mobile it becomes
 * a scrollable row of tabs. "Publications" appears only if hasPublications is set
 * (block B9; no caller passes it today).
 */
export async function BlogHeader({
  blogSlug,
  basePath,
  homeHref,
  name,
  current,
  hasPublications,
  hasWiki,
  hasMap,
  hasBibliography = true,
  hasMedia = true,
  hasLinks = true,
  actions,
}: BlogNavProps) {
  const [t, modules] = await Promise.all([getTranslations("BlogNav"), getActiveModules()]);
  // items of an optional module that is off are hidden (unknown list: nothing hidden)
  const on = (name: string) => modules === null || modules.includes(name);
  hasWiki = hasWiki && on("wiki");
  hasPublications = hasPublications && on("publications");
  hasBibliography = hasBibliography && on("notes");
  hasMap = hasMap && on("graph");
  const home = homeHref ?? (basePath || "/");
  const items: [BlogNavProps["current"], string, string][] = [
    ["posts", t("posts"), home],
    ...(hasWiki ? ([["wiki", t("wiki"), `${basePath}/wiki`]] as [BlogNavProps["current"], string, string][]) : []),
    ...(hasPublications ? ([["publications", t("publications"), `${basePath}/pub`]] as [BlogNavProps["current"], string, string][]) : []),
    ...(hasBibliography ? ([["bibliography", t("bibliography"), `${basePath}/bibliografia`]] as [BlogNavProps["current"], string, string][]) : []),
    ...(hasMedia ? ([["media", t("media"), `${basePath}/media`]] as [BlogNavProps["current"], string, string][]) : []),
    ...(hasLinks ? ([["links", t("links"), `${basePath}/link`]] as [BlogNavProps["current"], string, string][]) : []),
    ...(hasMap ? ([["map", t("map"), `${basePath}/mappa`]] as [BlogNavProps["current"], string, string][]) : []),
    ["search", t("search"), `${basePath}/search`],
  ];
  const search = (key: BlogNavProps["current"], className: string) =>
    key === "search" ? (
      <SearchTrigger key={key} blogSlug={blogSlug} basePath={basePath} title={name} className={className}>
        {t("search")}
      </SearchTrigger>
    ) : null;
  return (
    <header className="border-b border-border">
      <div className="mx-auto flex h-[60px] max-w-7xl items-center justify-between gap-6 px-5 lg:px-12">
        <div className="flex min-w-0 items-center gap-4">
          <PlatformMark />
          <div className="h-5 w-px shrink-0 bg-border" aria-hidden="true" />
          <Link href={home} className="truncate font-serif text-[19px] font-semibold text-foreground no-underline">
            {name}
          </Link>
          <nav className="hidden gap-5 text-sm text-muted md:flex">
            {items.map(([key, label, href]) =>
              key === "search" ? (
                search(key, `no-underline ${key === current ? "font-medium text-foreground" : "hover:text-foreground"}`)
              ) : (
                <Link
                  key={key}
                  href={href}
                  className={`no-underline ${key === current ? "font-medium text-foreground" : "hover:text-foreground"}`}
                >
                  {label}
                </Link>
              ),
            )}
          </nav>
        </div>
        <div className="flex items-center gap-4 text-sm">{actions}</div>
      </div>
      <nav className="flex gap-5 overflow-x-auto px-5 text-sm text-muted md:hidden">
        {items.map(([key, label, href]) =>
          key === "search" ? (
            search(key, `whitespace-nowrap pb-2.5 no-underline ${key === current ? "-mb-px border-b-2 border-primary font-semibold text-foreground" : ""}`)
          ) : (
            <Link
              key={key}
              href={href}
              className={`whitespace-nowrap pb-2.5 no-underline ${key === current ? "-mb-px border-b-2 border-primary font-semibold text-foreground" : ""}`}
            >
              {label}
            </Link>
          ),
        )}
      </nav>
    </header>
  );
}
