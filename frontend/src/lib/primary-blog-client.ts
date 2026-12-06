"use client";

import { useEffect, useState } from "react";

import { api } from "@/lib/api";
import { useSiteConfigValue } from "@/components/SiteConfigProvider";

/** Shared request for `GET /api/v1/config`: one call per page, even with many cards. */
let cached: Promise<string | null> | null = null;

/** Slug of the primary blog (solo mode only). The value comes from `SiteConfigProvider` (read on the server in the layout), so it
 * is already present on the first render, also in SSR. The `api.config.get()` fetch remains only as a fallback: without a
 * provider, or in solo mode when the provider has no slug. In platform mode no request is made. `null`
 * if there is no primary blog or the request fails. For client components only: on the server use
 * `getPrimaryBlogSlug()` (`@/lib/server-api`). */
export function usePrimaryBlogSlug(): string | null {
  const config = useSiteConfigValue();
  const fromProvider = config?.primarySlug ?? null;
  const needsFetch = !config || (config.deploymentMode === "solo" && !fromProvider);
  const [fetched, setFetched] = useState<string | null>(null);
  useEffect(() => {
    if (!needsFetch) return;
    let active = true;
    try {
      cached ??= api.config
        .get()
        .then((config) => config.primary_blog_slug ?? null)
        .catch(() => {
          cached = null;
          return null;
        });
    } catch {
      cached = null;
      return;
    }
    cached.then((value) => {
      if (active) setFetched(value);
    });
    return () => {
      active = false;
    };
  }, [needsFetch]);
  return fromProvider ?? (needsFetch ? fetched : null);
}
