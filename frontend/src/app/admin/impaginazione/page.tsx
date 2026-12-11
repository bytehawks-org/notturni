"use client";

import { useTranslations } from "next-intl";
import { useMemo } from "react";

import { LayoutBuilder, type LayoutBackend } from "@/components/layout/LayoutBuilder";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";

/** Visual builder of the platform home (administrators). In solo mode with a primary blog the home
 * is that blog: its owner edits it from the Space dashboard. */
export default function AdminLayoutPage() {
  const { authFetch } = useAuth();
  const t = useTranslations("Layouts");
  const backend = useMemo<LayoutBackend>(
    () => ({
      get: () => authFetch((token) => api.layouts.platform.get(token)),
      save: (layout) => authFetch((token) => api.layouts.platform.save(token, layout)),
      reset: () => authFetch((token) => api.layouts.platform.reset(token)),
    }),
    [authFetch]
  );
  return (
    <div className="flex max-w-6xl flex-col gap-6">
      <h1 className="text-2xl font-semibold text-foreground">{t("adminTitle")}</h1>
      <LayoutBuilder owner="platform" backend={backend} viewHref="/" />
    </div>
  );
}
