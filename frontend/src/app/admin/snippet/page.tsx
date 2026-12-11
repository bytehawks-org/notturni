"use client";

import { useTranslations } from "next-intl";
import { useMemo } from "react";

import { SnippetManager, type SnippetBackend } from "@/components/snippets/SnippetManager";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";

/** Platform snippets (administrators): usable in every Space, after the base ones. */
export default function AdminSnippetsPage() {
  const { authFetch } = useAuth();
  const t = useTranslations("Snippets");
  const backend = useMemo<SnippetBackend>(
    () => ({
      list: () => authFetch((token) => api.snippets.platform.list(token)),
      create: (input) => authFetch((token) => api.snippets.platform.create(token, input)),
      update: (id, input) => authFetch((token) => api.snippets.platform.update(token, id, input)),
      remove: (id) => authFetch((token) => api.snippets.platform.remove(token, id)),
      preview: (input) => authFetch((token) => api.snippets.platform.preview(token, input)),
    }),
    [authFetch]
  );
  return (
    <div className="flex max-w-4xl flex-col gap-6">
      <h1 className="text-2xl font-semibold text-foreground">{t("adminTitle")}</h1>
      <SnippetManager backend={backend} editable="platform" />
    </div>
  );
}
