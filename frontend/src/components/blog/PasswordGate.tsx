"use client";

import { useTranslations } from "next-intl";
import { type FormEvent, useCallback, useEffect, useState } from "react";

import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { GatedPost } from "@/lib/gated-post";

const UNLOCK_HEADER = "x-noct-post-unlock";

/** Unlock tokens live for the browser tab only (they expire on the server after 12 hours anyway). */
const storageKey = (postId: string) => `noct:unlock:${postId}`;

function storedToken(postId: string): string | null {
  try {
    return window.sessionStorage.getItem(storageKey(postId));
  } catch {
    return null;
  }
}

function storeToken(postId: string, token: string | null) {
  try {
    if (token) window.sessionStorage.setItem(storageKey(postId), token);
    else window.sessionStorage.removeItem(storageKey(postId));
  } catch {
    // storage disabled: the reader types the password again on the next visit
  }
}

/** Reads the post through the server route, with an unlock token or the session of a member. `null`: still locked. */
async function fetchOpened(
  blogSlug: string,
  postSlug: string,
  auth: { unlock?: string; bearer?: string },
): Promise<GatedPost | null> {
  const headers: Record<string, string> = {};
  if (auth.unlock) headers[UNLOCK_HEADER] = auth.unlock;
  if (auth.bearer) headers.Authorization = `Bearer ${auth.bearer}`;
  const res = await fetch(`/api/gated-post?${new URLSearchParams({ blog: blogSlug, post: postSlug })}`, {
    headers,
    cache: "no-store",
  });
  if (res.status === 403) return null;
  if (!res.ok) throw new ApiClientError(res.status, "Contenuto non disponibile.");
  return (await res.json()) as GatedPost;
}

export interface PasswordGateProps {
  postId: string;
  blogSlug: string;
  postSlug: string;
  className?: string;
}

/** Stands in for the body of a password-protected post (`locked: true`). The server HTML has no text. A member of
 * the Space gets the post at once (session), a reader who already unlocked it in this tab too (stored token);
 * the others get a password form. The opened body is rendered on the server by `/api/gated-post`. */
export function PasswordGate({ postId, blogSlug, postSlug, className }: PasswordGateProps) {
  const t = useTranslations("PasswordGate");
  const { user, loading, authFetch } = useAuth();
  const [opened, setOpened] = useState<GatedPost | null>(null);
  const [checking, setChecking] = useState(true);
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const openWith = useCallback(
    async (unlock: string | undefined): Promise<GatedPost | null> => {
      if (user) {
        return authFetch((bearer) => fetchOpened(blogSlug, postSlug, { unlock, bearer }));
      }
      return unlock ? fetchOpened(blogSlug, postSlug, { unlock }) : null;
    },
    [user, authFetch, blogSlug, postSlug],
  );

  useEffect(() => {
    if (loading) return;
    let cancelled = false;
    const token = storedToken(postId) ?? undefined;
    openWith(token)
      .then((post) => {
        if (cancelled) return;
        if (!post && token) storeToken(postId, null);
        setOpened(post);
      })
      .catch(() => undefined)
      .finally(() => {
        if (!cancelled) setChecking(false);
      });
    return () => {
      cancelled = true;
    };
  }, [loading, openWith, postId]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!password) return;
    setBusy(true);
    setError(null);
    try {
      const { token } = await api.posts.unlock(postId, password);
      const post = await openWith(token);
      if (!post) {
        setError(t("error"));
        return;
      }
      storeToken(postId, token);
      setOpened(post);
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 403) setError(t("wrong"));
      else if (err instanceof ApiClientError && err.status === 429) setError(t("tooMany"));
      else setError(t("error"));
    } finally {
      setBusy(false);
    }
  }

  if (opened) {
    return (
      <>
        {opened.subtitle ? (
          <p className="mt-2 font-serif text-[24px] italic leading-snug text-muted md:text-[30px]">{opened.subtitle}</p>
        ) : null}
        {/* sanitized on the server by `renderPost` (DOMPurify) */}
        <div
          className={className ?? "notturni-prose notturni-prose--reading mt-8 leading-[1.7]"}
          dangerouslySetInnerHTML={{ __html: opened.html }}
        />
      </>
    );
  }

  if (loading || checking) return <div className="mt-8" aria-busy="true" />;

  return (
    <form onSubmit={submit} className="mt-8 flex max-w-md flex-col gap-3 rounded-xl border border-border bg-surface px-5 py-5">
      <p className="text-[15px] leading-relaxed text-foreground/80">{t("notice")}</p>
      <label className="flex flex-col gap-1 text-sm">
        <span className="font-medium text-foreground">{t("label")}</span>
        <input
          type="password"
          autoComplete="off"
          required
          maxLength={200}
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          className="rounded-lg border border-border bg-background px-3 py-2 text-foreground"
        />
      </label>
      {error && (
        <p role="alert" className="text-sm text-danger">
          {error}
        </p>
      )}
      <div>
        <button
          type="submit"
          disabled={busy || !password}
          className="rounded-lg bg-primary px-4 py-2 text-sm font-medium text-background disabled:opacity-50"
        >
          {busy ? t("opening") : t("submit")}
        </button>
      </div>
    </form>
  );
}
