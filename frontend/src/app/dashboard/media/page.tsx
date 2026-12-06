"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useMemo, useState } from "react";

import { type ManagerBlog, MediaManager, type MediaMetadata } from "@/components/media/MediaManager";
import type { ManagerMedia } from "@/components/media/media-view";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { Blog, MembershipBlog, MyMediaFile } from "@/lib/types";

/** Media of all the user's blogs in one manager. Actions run on each file's own blog, and only
 * where the user writes (owner, author or co-author). The server enforces the same rule. */
export default function MyMediaPage() {
  const { authFetch, user } = useAuth();
  const t = useTranslations("MyMediaPage");
  const tc = useTranslations("Common");
  const [items, setItems] = useState<ManagerMedia[] | null>(null);
  const [memberships, setMemberships] = useState<MembershipBlog[]>([]);
  const [owned, setOwned] = useState<Blog[]>([]);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    Promise.all([
      authFetch((token) => api.users.myMedia(token)),
      authFetch((token) => api.blogs.memberOf(token)),
      authFetch((token) => api.blogs.listMine(token)),
    ])
      .then(([media, memberOf, mine]: [MyMediaFile[], MembershipBlog[], Blog[]]) => {
        setError(null);
        setMemberships(memberOf);
        setOwned(mine);
        setItems(media);
      })
      .catch((err) => setError(err instanceof ApiClientError ? err.message : tc("unexpectedError")));
  }, [authFetch, tc]);

  useEffect(load, [load]);

  // Writable blogs: the blogs the user owns (owners have no membership row), plus those where the role
  // is author or co-author.
  const blogs = useMemo<ManagerBlog[]>(() => {
    const bySlug = new Map<string, ManagerBlog>();
    for (const b of owned) bySlug.set(b.slug, { slug: b.slug, title: b.title, writable: true });
    for (const m of memberships) {
      const writable = m.blog.owner_id === user?.id || m.role === "autore" || m.role === "co_autore";
      bySlug.set(m.blog.slug, { slug: m.blog.slug, title: m.blog.title, writable });
    }
    for (const m of items ?? []) {
      if (!bySlug.has(m.blog_slug)) bySlug.set(m.blog_slug, { slug: m.blog_slug, title: m.blog_title ?? m.blog_slug, writable: false });
    }
    return [...bySlug.values()];
  }, [owned, memberships, items, user?.id]);

  return (
    <div className="mx-auto max-w-6xl">
      <div className="mb-5 flex flex-col gap-0.5">
        <h1 className="font-serif text-2xl font-medium text-foreground">{t("title")}</h1>
        <p className="text-[13px] text-muted">{items ? t("subtitle", { count: items.length }) : tc("loading")}</p>
      </div>

      <MediaManager
        scope="all"
        items={items}
        error={error}
        blogs={blogs}
        onSave={(media, payload: MediaMetadata) =>
          authFetch((token) => api.blogs.updateMedia(token, media.blog_slug, media.id, payload)).finally(load)
        }
        onDelete={(media) => authFetch((token) => api.blogs.deleteMedia(token, media.blog_slug, media.id)).finally(load)}
        onEdit={(media, payload) => authFetch((token) => api.blogs.editMedia(token, media.blog_slug, media.id, payload)).finally(load)}
        onBulkDelete={(slug, ids) => authFetch((token) => api.blogs.deleteUnusedMedia(token, slug, ids)).finally(load)}
        onUpload={(file, slug, options) => authFetch((token) => api.blogs.uploadMedia(token, slug, file, options)).finally(load)}
      />
    </div>
  );
}
