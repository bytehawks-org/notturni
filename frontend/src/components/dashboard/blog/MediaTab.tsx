"use client";

import { useCallback, useEffect, useState } from "react";

import type { ManagerMedia } from "@/components/media/media-view";
import { MediaManager, type MediaMetadata } from "@/components/media/MediaManager";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { MediaFile } from "@/lib/types";

import { errorMessage } from "./shared";

/** Media tab of one blog: loads the blog library and hands every action to the shared manager. */
export function MediaTab({ blogSlug, canWrite }: { blogSlug: string; canWrite: boolean }) {
  const { authFetch } = useAuth();
  const [items, setItems] = useState<ManagerMedia[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    authFetch((token) => api.blogs.mediaLibrary(token, blogSlug))
      .then((library) => {
        setError(null);
        setItems(library.items.map((m) => toManagerMedia(m, blogSlug)));
      })
      .catch((err) => setError(errorMessage(err)));
  }, [authFetch, blogSlug]);
  useEffect(load, [load]);

  return (
    <MediaManager
      scope="blog"
      items={items}
      error={error}
      blogs={[{ slug: blogSlug, title: blogSlug, writable: canWrite }]}
      onSave={(media, payload: MediaMetadata) =>
        authFetch((token) => api.blogs.updateMedia(token, media.blog_slug, media.id, payload)).finally(load)
      }
      onDelete={(media) => authFetch((token) => api.blogs.deleteMedia(token, media.blog_slug, media.id)).finally(load)}
      onEdit={(media, payload) => authFetch((token) => api.blogs.editMedia(token, media.blog_slug, media.id, payload)).finally(load)}
      onBulkDelete={(slug, ids) => authFetch((token) => api.blogs.deleteUnusedMedia(token, slug, ids)).finally(load)}
      onUpload={(file, slug, options) => authFetch((token) => api.blogs.uploadMedia(token, slug, file, options)).finally(load)}
      onSync={() => authFetch((token) => api.blogs.syncMediaLibrary(token, blogSlug)).finally(load)}
    />
  );
}

/** Maps a blog-scoped media file to the manager shape. */
export function toManagerMedia(m: MediaFile, blogSlug: string, blogTitle: string | null = null): ManagerMedia {
  return { ...m, blog_slug: blogSlug, blog_title: blogTitle };
}
