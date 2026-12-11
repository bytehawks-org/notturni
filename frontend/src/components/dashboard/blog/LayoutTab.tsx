"use client";

import { useTranslations } from "next-intl";
import { useMemo } from "react";

import { LayoutPages, withPreview, type LayoutBackend, type PreviewHref } from "@/components/layout/LayoutBuilder";
import { Alert } from "@/components/ui/Alert";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";

/** Visual builder of the Space pages (module `layouts`, owner only): the home, the home filtered by
 * category and the newsletter frame. Wiki and docs Spaces show their index as home: a saved home
 * layout replaces it, with the `index` block. */
export function LayoutTab({ blogSlug, viewHref, feedMode }: { blogSlug: string; viewHref: string; feedMode: boolean }) {
  const { authFetch } = useAuth();
  const t = useTranslations("Layouts");
  const backend = useMemo<LayoutBackend>(
    () => ({
      get: (page) => authFetch((token) => api.layouts.get(token, blogSlug, page)),
      save: (page, layout) => authFetch((token) => api.layouts.save(token, blogSlug, layout, page)),
      reset: (page) => authFetch((token) => api.layouts.reset(token, blogSlug, page)),
      preview: (page, layout) => authFetch((token) => api.layouts.preview(token, blogSlug, layout, page)),
    }),
    [authFetch, blogSlug]
  );
  const href = useMemo<PreviewHref>(
    () => (page, token, sample) => {
      const base = page === "category" ? `${viewHref}${viewHref.includes("?") ? "&" : "?"}category=${encodeURIComponent(sample || "esempio")}` : viewHref;
      return withPreview(base, token);
    },
    [viewHref]
  );
  return (
    <LayoutPages
      owner="space"
      backend={backend}
      href={href}
      notice={feedMode ? undefined : <Alert kind="info">{t("wikiNotice")}</Alert>}
    />
  );
}
