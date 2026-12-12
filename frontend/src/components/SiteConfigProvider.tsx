"use client";

import { createContext, useContext } from "react";

import { setClientConfig, DEFAULT_SITE_NAME, type SiteConfig } from "@/lib/site";

/** Configuration resolved on the server, plus the primary blog slug (solo mode only; `null` elsewhere) and the
 * active optional modules (`null` if unknown: nothing is hidden). */
export type SiteConfigValue = SiteConfig & { primarySlug: string | null; modules: string[] | null };

const SiteConfigContext = createContext<SiteConfigValue | null>(null);

/** Makes the configuration resolved at runtime on the server available to the client (see `lib/site.ts`).
 * `setClientConfig` runs during render, before the children. So the first render, the hydration and the
 * `fetch` calls in effects all see the right URLs. The name comes through the context, because it can
 * depend on the language (settings of `/admin/seo`). It must match between SSR and hydration. The primary
 * slug comes from the server (`getPrimaryBlogSlug()` in the layout), so the first SSR render already knows it. */
export function SiteConfigProvider({
  config,
  primarySlug = null,
  modules = null,
  children,
}: {
  config: SiteConfig;
  primarySlug?: string | null;
  modules?: string[] | null;
  children: React.ReactNode;
}) {
  setClientConfig(config);
  const value: SiteConfigValue = { ...config, primarySlug, modules };
  return <SiteConfigContext.Provider value={value}>{children}</SiteConfigContext.Provider>;
}

/** Configuration from the provider, or `null` if the component is not under a `SiteConfigProvider`. */
export function useSiteConfigValue(): SiteConfigValue | null {
  return useContext(SiteConfigContext);
}

/** Platform name to show in the interface (client component). */
export function useSiteName(): string {
  return useContext(SiteConfigContext)?.siteName ?? DEFAULT_SITE_NAME;
}

/** Deployment flags (solo or platform, subdomains) for client components. Without a provider, the platform
 * defaults apply (behavior unchanged). */
export function useSiteFlags(): { isSolo: boolean; subdomainsEnabled: boolean } {
  const config = useContext(SiteConfigContext);
  return { isSolo: config?.deploymentMode === "solo", subdomainsEnabled: config?.subdomainsEnabled ?? true };
}

/** Whether an optional module is active (`modules` of `GET /config`, read on the server in the layout). Without a
 * provider or with an unknown list: `true`, nothing is hidden. */
export function useModule(name: string): boolean {
  const modules = useContext(SiteConfigContext)?.modules ?? null;
  return modules === null || modules.includes(name);
}

/** Like `useModule`, for many modules at once: `active("wiki")`. */
export function useModules(): (name: string) => boolean {
  const modules = useContext(SiteConfigContext)?.modules ?? null;
  return (name: string) => modules === null || modules.includes(name);
}
