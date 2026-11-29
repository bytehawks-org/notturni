import { getTranslations } from "next-intl/server";
import Link from "next/link";
import type { ReactNode } from "react";

import { SearchTrigger } from "@/components/SearchTrigger";

import { PlatformMark } from "./PlatformMark";

export interface BlogNavProps {
  /** Slug del blog: ambito della ricerca aperta dalla voce "ricerca". */
  blogSlug: string;
  /** Prefisso dei link interni al blog: `/{slug}` se la pagina è raggiunta
   * path-based, stringa vuota se raggiunta dal proprio sottodominio — vedi
   * `src/lib/blog-path.ts::blogBasePath`. Ogni chiamante lo calcola dal
   * proprio `params`/host, BlogHeader non lo ricava da solo per restare un
   * Server Component senza bisogno di rileggere l'header Host più volte. */
  basePath: string;
  /** Href della home del blog (`links.homeHref` da `blogLinks`). Omesso: `basePath || "/"`. Diverso da
   * `basePath` solo per il blog primario in solo, la cui home è `/` anche se le sottopagine stanno su `/{slug}`. */
  homeHref?: string;
  name: string;
  current: "posts" | "publications" | "bibliography" | "media" | "links" | "map" | "search";
  hasPublications?: boolean;
  /** Voce "Mappa" (`/{slug}/mappa`): solo se il proprietario ha abilitato la mappa pubblica. */
  hasMap?: boolean;
  actions?: ReactNode;
}

/**
 * Header pubblico del blog (mockup 1a/2a/3f): nome + nav secondaria. Su mobile
 * diventa una riga di tab scorrevole. "Pubblicazioni" appare solo se
 * hasPublications (blocco B9, nessun chiamante lo passa oggi).
 */
export async function BlogHeader({ blogSlug, basePath, homeHref, name, current, hasPublications, hasMap, actions }: BlogNavProps) {
  const t = await getTranslations("BlogNav");
  const home = homeHref ?? (basePath || "/");
  const items: [BlogNavProps["current"], string, string][] = [
    ["posts", t("posts"), home],
    ...(hasPublications ? ([["publications", t("publications"), `${basePath}/pub`]] as [BlogNavProps["current"], string, string][]) : []),
    ["bibliography", t("bibliography"), `${basePath}/bibliografia`],
    ["media", t("media"), `${basePath}/media`],
    ["links", t("links"), `${basePath}/link`],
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
