"use client";

import { useTranslations } from "next-intl";
import Link from "next/link";
import { useEffect, useState } from "react";

import { Button } from "@/components/ui/Button";
import { useToast } from "@/components/ui/Toast";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";

/** Follow/unfollow button on the public profile (mockup 3e).
 *
 * The "already following" state comes from the visitor's own following list
 * (`GET /users/{viewer}/following`, owner token): the public follower list hides
 * readers, unlisted users and users with private lists, so it cannot answer the question.
 * `null` means the state is not known yet; the button stays disabled until it is. */
export function FollowUserButton({ username }: { username: string }) {
  const { user, loading, authFetch } = useAuth();
  const t = useTranslations("PublicProfile");
  const tc = useTranslations("Common");
  const toast = useToast();
  const [isFollowing, setIsFollowing] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);

  const canFollow = !!user && user.username !== username;
  const viewer = user?.username;

  useEffect(() => {
    if (!viewer || viewer === username) return;
    let cancelled = false;
    authFetch((token) => api.users.following(viewer, token))
      .then((list) => {
        if (!cancelled) setIsFollowing(list.some((u) => u.username === username));
      })
      .catch(() => {
        if (!cancelled) setIsFollowing(null);
      });
    return () => {
      cancelled = true;
    };
  }, [viewer, username, authFetch]);

  async function toggle() {
    if (!user || isFollowing === null) return;
    setBusy(true);
    try {
      if (isFollowing) {
        await authFetch((token) => api.users.unfollow(token, username));
        setIsFollowing(false);
      } else {
        await authFetch((token) => api.users.follow(token, username));
        setIsFollowing(true);
      }
    } catch {
      // authFetch rethrows every non-401 error (see lib/auth-context.tsx). Without
      // this catch, the rejection went unnoticed and the user saw no sign of a failed follow or unfollow.
      toast(tc("unexpectedError"), "danger");
    } finally {
      setBusy(false);
    }
  }

  if (loading) return null;
  if (canFollow) {
    return (
      <Button
        variant={isFollowing ? "secondary" : "primary"}
        onClick={toggle}
        disabled={busy || isFollowing === null}
      >
        {isFollowing ? t("unfollow") : t("follow")}
      </Button>
    );
  }
  if (!user) {
    return (
      <Link href="/login">
        <Button variant="secondary">{t("follow")}</Button>
      </Link>
    );
  }
  return null;
}
