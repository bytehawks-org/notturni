import type { Metadata, ResolvingMetadata } from "next";
import { getLocale } from "next-intl/server";

import { getSiteSeo } from "@/lib/server-api";
import { isSolo, siteConfig } from "@/lib/site";

type OpenGraph = NonNullable<Metadata["openGraph"]>;

/** Open Graph di una pagina arricchito con quello del portale. Next unisce i metadata dei segmenti in modo
 * *superficiale*: una pagina che definisce `openGraph` sostituisce per intero quello del layout e perderebbe nome
 * del sito, lingua e immagine di condivisione. Qui si riprendono dal layout (`parent`) ciò che la pagina non
 * dichiara: l'immagine del portale fa da ripiego quando la pagina non ne ha una propria. */
export async function withSiteOpenGraph(parent: ResolvingMetadata, og: OpenGraph): Promise<OpenGraph> {
  const site = (await parent).openGraph;
  return {
    ...og,
    siteName: og.siteName ?? site?.siteName ?? undefined,
    locale: og.locale ?? site?.locale ?? undefined,
    images: og.images ?? site?.images ?? undefined,
  } as OpenGraph;
}

/** Parts of a space page title. A missing or blank part is omitted with its separator. */
export interface SpaceTitleParts {
  page?: string | null;
  title?: string | null;
  subtitle?: string | null;
}

/** Full browser title of a space page, pure: `Page · Title · Subtitle`, plus ` | Powered by <platform>` in platform
 * mode (never in solo). With no parts it is the platform name alone. */
export function spaceTitle(
  { page, title, subtitle }: SpaceTitleParts,
  { platformName, solo }: { platformName: string; solo: boolean },
): string {
  const parts = [page, title, subtitle].map((part) => part?.trim() ?? "").filter((part) => part.length > 0);
  if (parts.length === 0) return platformName;
  const suffix = solo ? "" : ` | Powered by ${platformName}`;
  return `${parts.join(" · ")}${suffix}`;
}

/** Absolute title of a space page (`title` of a Metadata object). Absolute on purpose: a Next title template of a
 * parent segment does not reach the page of its own segment, so every space title is composed here. Reads the
 * platform name (`/admin/seo` or env) and the deployment mode. */
export async function spaceTitleOf(parts: SpaceTitleParts): Promise<{ absolute: string }> {
  const seo = await getSiteSeo(await getLocale());
  const platformName = seo?.site_name || siteConfig().siteName;
  return { absolute: spaceTitle(parts, { platformName, solo: isSolo() }) };
}

/** Icons of a space page. The space favicon replaces the portal icons; without one the page has no icon link at all.
 * Next merges `icons` shallowly, so an object with an empty `icon` list also drops the parent's `apple` entry. */
export function spaceIcons(faviconUrl: string | null | undefined): NonNullable<Metadata["icons"]> {
  return { icon: faviconUrl ? faviconUrl : [] };
}
