"use client";

import { useTranslations } from "next-intl";
import Link from "next/link";
import { useEffect, useState } from "react";

import { useSiteFlags } from "@/components/SiteConfigProvider";
import { Button } from "@/components/ui/Button";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";

/** "Follow · N" button in the blog header (mockup 1a/3f). The "already following" state comes
 * from the signed-in user's own row (`GET /blogs/{slug}/follow`). The count comes from the public
 * follower list (`GET /blogs/{slug}/followers`), which hides readers, unlisted and private-list users.
 * The button stays disabled until the state is known. In solo mode the count is hidden. */
export function FollowBlogButton({ slug }: { slug: string }) {
  const { user, loading, authFetch } = useAuth();
  const { isSolo } = useSiteFlags();
  const t = useTranslations("BlogPage");
  const [followers, setFollowers] = useState<string[] | null>(null);
  const [following, setFollowing] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const signedIn = !!user;

  useEffect(() => {
    api.blogs
      .followers(slug)
      .then((list) => setFollowers(list.map((f) => f.username)))
      .catch(() => setFollowers([]));
  }, [slug]);

  useEffect(() => {
    if (!signedIn) return;
    let cancelled = false;
    authFetch((token) => api.blogs.followStatus(token, slug))
      .then((res) => {
        if (!cancelled) setFollowing(res.following);
      })
      .catch(() => {
        if (!cancelled) setFollowing(null);
      });
    return () => {
      cancelled = true;
    };
  }, [signedIn, slug, authFetch]);

  const isFollowing = following === true;
  const count = followers?.length ?? null;
  const showCount = !isSolo && count !== null;
  const label = `${isFollowing ? t("following") : t("follow")}${showCount ? ` · ${count}` : ""}`;

  async function toggle() {
    if (!user || following === null) return;
    setBusy(true);
    try {
      if (isFollowing) {
        await authFetch((token) => api.blogs.unfollow(token, slug));
        setFollowing(false);
        setFollowers((prev) => prev?.filter((u) => u !== user.username) ?? null);
      } else {
        await authFetch((token) => api.blogs.follow(token, slug));
        setFollowing(true);
        setFollowers((prev) => (prev ? (prev.includes(user.username) ? prev : [...prev, user.username]) : [user.username]));
      }
    } catch {
      // The backend already reports the error with a 4xx status. No extra feedback here.
    } finally {
      setBusy(false);
    }
  }

  if (loading) return null;
  if (!user) {
    return (
      <Link href="/login">
        <Button size="sm" variant="secondary">
          {label}
        </Button>
      </Link>
    );
  }
  return (
    <Button
      size="sm"
      variant={isFollowing ? "secondary" : "primary"}
      onClick={toggle}
      disabled={busy || following === null}
    >
      {label}
    </Button>
  );
}
