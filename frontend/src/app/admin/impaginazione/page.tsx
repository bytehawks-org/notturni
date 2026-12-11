"use client";

import { useTranslations } from "next-intl";
import { useMemo } from "react";

import { LayoutPages, withPreview, type LayoutBackend, type PreviewHref } from "@/components/layout/LayoutBuilder";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { LayoutPage } from "@/lib/layout";

/** Address of a platform page; `sample` is the tag or category of the `tag` and `category` pages. */
const platformHref = (page: LayoutPage, sample: string): string => {
  const value = encodeURIComponent(sample || "esempio");
  switch (page) {
    case "blogs":
      return "/blogs";
    case "users":
      return "/users";
    case "tag":
      return `/tag/${value}`;
    case "category":
      return `/?category=${value}`;
    default:
      return "/";
  }
};

/** Visual builder of the platform pages (administrators). In solo mode with a primary blog the home
 * is that blog: its owner edits it from the Space dashboard. */
export default function AdminLayoutPage() {
  const { authFetch } = useAuth();
  const t = useTranslations("Layouts");
  const backend = useMemo<LayoutBackend>(
    () => ({
      get: (page) => authFetch((token) => api.layouts.platform.get(token, page)),
      save: (page, layout) => authFetch((token) => api.layouts.platform.save(token, layout, page)),
      reset: (page) => authFetch((token) => api.layouts.platform.reset(token, page)),
      preview: (page, layout) => authFetch((token) => api.layouts.platform.preview(token, layout, page)),
    }),
    [authFetch]
  );
  const href = useMemo<PreviewHref>(() => (page, token, sample) => withPreview(platformHref(page, sample), token), []);
  return (
    <div className="flex max-w-6xl flex-col gap-6">
      <h1 className="text-2xl font-semibold text-foreground">{t("adminTitle")}</h1>
      <LayoutPages owner="platform" backend={backend} href={href} />
    </div>
  );
}
