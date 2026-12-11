"use client";

import { useTranslations } from "next-intl";
import { useMemo } from "react";

import { LayoutBuilder, type LayoutBackend } from "@/components/layout/LayoutBuilder";
import { Alert } from "@/components/ui/Alert";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";

/** Visual builder of the Space home (module `layouts`, owner only). Wiki and docs Spaces show their
 * index as home: the layout applies only to the feed display. */
export function LayoutTab({ blogSlug, viewHref, feedMode }: { blogSlug: string; viewHref: string; feedMode: boolean }) {
  const { authFetch } = useAuth();
  const t = useTranslations("Layouts");
  const backend = useMemo<LayoutBackend>(
    () => ({
      get: () => authFetch((token) => api.layouts.get(token, blogSlug)),
      save: (layout) => authFetch((token) => api.layouts.save(token, blogSlug, layout)),
      reset: () => authFetch((token) => api.layouts.reset(token, blogSlug)),
    }),
    [authFetch, blogSlug]
  );
  return (
    <LayoutBuilder
      owner="space"
      backend={backend}
      viewHref={viewHref}
      notice={feedMode ? undefined : <Alert kind="info">{t("wikiNotice")}</Alert>}
    />
  );
}
