"use client";

import { useMemo } from "react";

import { SnippetManager, type SnippetBackend } from "@/components/snippets/SnippetManager";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";

/** Snippets of the Space (module `snippets`): the owner manages them, everybody sees the catalog. */
export function SnippetsTab({ blogSlug, isOwner }: { blogSlug: string; isOwner: boolean }) {
  const { authFetch } = useAuth();
  const backend = useMemo<SnippetBackend>(
    () => ({
      list: () => authFetch((token) => api.snippets.list(token, blogSlug)),
      create: (input) => authFetch((token) => api.snippets.create(token, blogSlug, input)),
      update: (id, input) => authFetch((token) => api.snippets.update(token, blogSlug, id, input)),
      remove: (id) => authFetch((token) => api.snippets.remove(token, blogSlug, id)),
      preview: (input) => authFetch((token) => api.snippets.preview(token, blogSlug, input)),
    }),
    [authFetch, blogSlug]
  );
  return <SnippetManager backend={backend} editable={isOwner ? "space" : null} />;
}
