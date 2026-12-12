"use client";

import { useTranslations } from "next-intl";
import Link from "next/link";
import { useEffect, useState } from "react";

import { RevisionsPanel } from "@/components/editor/RevisionsPanel";
import { Alert } from "@/components/ui/Alert";
import { api, ApiClientError } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { Post } from "@/lib/types";

/** Revision history of a published wiki page, for its readers (`public_history_enabled`). The page is resolved
 * in the browser, so a signed-in reader of a members-only Space sees it too. Read-only: restoring is for
 * the writers, from the editor. */
export function PublicHistory({ blogSlug, postSlug, pageHref }: { blogSlug: string; postSlug: string; pageHref: string }) {
  const { accessToken, loading } = useAuth();
  const t = useTranslations("PublicHistory");
  const [post, setPost] = useState<Post | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (loading) return;
    api.posts
      .getByPermalink(accessToken, blogSlug, postSlug)
      .then(setPost)
      .catch((err) => setError(err instanceof ApiClientError && err.status !== 404 ? err.message : t("notFound")));
  }, [accessToken, loading, blogSlug, postSlug, t]);

  if (error) return <Alert kind="error">{error}</Alert>;
  if (!post) return <p className="text-sm text-muted">…</p>;
  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-col gap-2">
        <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("eyebrow")}</span>
        <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground">{post.title}</h1>
        <Link href={pageHref} className="self-start text-sm text-primary no-underline hover:underline">
          ← {t("backToPage")}
        </Link>
      </header>
      <p className="text-sm text-muted">{t("hint")}</p>
      <RevisionsPanel postId={post.id} refreshKey={0} canRestore={false} onRestore={async () => {}} publicAccess />
    </div>
  );
}
