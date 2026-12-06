"use client";

import { useLocale, useTranslations } from "next-intl";
import Image from "next/image";
import Link from "next/link";
import Script from "next/script";
import { useEffect, useMemo, useState, type FormEvent } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { FieldGroup, Input, Label, TextArea } from "@/components/ui/Field";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { formatDate } from "@/lib/format";
import { useNonce } from "@/lib/nonce-context";
import type { Comment, CommentsMode } from "@/lib/types";

interface CommentFormProps {
  postId: string;
  parentId: string | null;
  mode: CommentsMode;
  turnstileSiteKey: string | null;
  onPosted: (comment: Comment) => void;
  onCancel?: () => void;
}

function CommentForm({ postId, parentId, mode, turnstileSiteKey, onPosted, onCancel }: CommentFormProps) {
  const { user, accessToken } = useAuth();
  const t = useTranslations("CommentsSection");
  const tc = useTranslations("Common");
  const [content, setContent] = useState("");
  const [authorDisplayName, setAuthorDisplayName] = useState("");
  const [authorEmail, setAuthorEmail] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const needsAnonymousFields = !user && mode === "everyone";

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitting(true);
    setError(null);
    try {
      const captchaToken = needsAnonymousFields
        ? (new FormData(event.currentTarget).get("cf-turnstile-response") as string | null)
        : undefined;
      const comment = await api.comments.create(user ? accessToken : null, postId, {
        content,
        parent_id: parentId ?? undefined,
        author_display_name: needsAnonymousFields ? authorDisplayName : undefined,
        author_email: needsAnonymousFields ? authorEmail : undefined,
        captcha_token: captchaToken ?? undefined,
      });
      setContent("");
      setAuthorDisplayName("");
      setAuthorEmail("");
      onPosted(comment);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <form onSubmit={handleSubmit} className="space-y-3">
      {needsAnonymousFields && (
        <div className="flex flex-wrap gap-3">
          <div className="flex-1">
            <Label htmlFor={`author-${parentId ?? "top"}`}>{t("name")}</Label>
            <Input
              id={`author-${parentId ?? "top"}`}
              required
              value={authorDisplayName}
              onChange={(e) => setAuthorDisplayName(e.target.value)}
            />
          </div>
          <div className="flex-1">
            <Label htmlFor={`email-${parentId ?? "top"}`}>{t("emailNotPublished")}</Label>
            <Input
              id={`email-${parentId ?? "top"}`}
              type="email"
              required
              value={authorEmail}
              onChange={(e) => setAuthorEmail(e.target.value)}
            />
          </div>
        </div>
      )}
      <FieldGroup className="mb-0">
        <TextArea
          required
          placeholder={parentId ? t("replyPlaceholder") : t("placeholder")}
          value={content}
          onChange={(e) => setContent(e.target.value)}
        />
      </FieldGroup>
      {needsAnonymousFields && turnstileSiteKey && <div className="cf-turnstile" data-sitekey={turnstileSiteKey} />}
      {error && <Alert kind="error">{error}</Alert>}
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={submitting}>
          {submitting ? t("sending") : t("send")}
        </Button>
        {onCancel && (
          <Button type="button" variant="secondary" size="sm" onClick={onCancel}>
            {tc("cancel")}
          </Button>
        )}
      </div>
    </form>
  );
}

function CommentBody({ comment }: { comment: Comment }) {
  const locale = useLocale();
  return (
    <>
      <div className="flex items-center gap-2 text-[13px]">
        {comment.author_avatar_url ? (
          <Image
            src={comment.author_avatar_url}
            alt=""
            width={24}
            height={24}
            className="h-6 w-6 rounded-full object-cover"
            unoptimized
          />
        ) : (
          <span className="grid h-6 w-6 place-items-center rounded-full bg-primary/15 font-serif text-xs text-primary">
            {comment.author_display_name[0]?.toUpperCase()}
          </span>
        )}
        <span className="font-medium text-foreground">{comment.author_display_name}</span>
        <span className="text-muted">· {formatDate(comment.created_at, locale)}</span>
      </div>
      <p className="mt-2 whitespace-pre-wrap text-[15px] leading-relaxed text-foreground/90">{comment.content}</p>
    </>
  );
}

/** "Report" on a comment of someone else, for any signed-in user (readers included): a note for the moderators. */
function ReportComment({ comment }: { comment: Comment }) {
  const { user, accessToken } = useAuth();
  const t = useTranslations("CommentsSection");
  const tc = useTranslations("Common");
  const [open, setOpen] = useState(false);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [sent, setSent] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!user || !accessToken || comment.author_id === user.id) return null;
  if (sent) return <span className="ml-3 text-[13px] text-muted">{t("reportSent")}</span>;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!accessToken) return;
    setBusy(true);
    setError(null);
    try {
      await api.comments.report(accessToken, comment.id, note.trim());
      setSent(true);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <button type="button" onClick={() => setOpen((v) => !v)} className="ml-3 text-[13px] text-muted hover:text-foreground">
        {t("report")}
      </button>
      {open && (
        <form onSubmit={submit} className="mt-2 space-y-2">
          <TextArea
            required
            maxLength={1000}
            aria-label={t("reportNote")}
            placeholder={t("reportNote")}
            value={note}
            onChange={(e) => setNote(e.target.value)}
          />
          {error && <Alert kind="error">{error}</Alert>}
          <Button type="submit" size="sm" disabled={busy || note.trim().length === 0}>
            {t("reportSend")}
          </Button>
        </form>
      )}
    </>
  );
}

function CommentItem({
  comment,
  replies,
  postId,
  mode,
  turnstileSiteKey,
  onPosted,
}: {
  comment: Comment;
  replies: Comment[];
  postId: string;
  mode: CommentsMode;
  turnstileSiteKey: string | null;
  onPosted: (comment: Comment) => void;
}) {
  const { user } = useAuth();
  const t = useTranslations("CommentsSection");
  const tc = useTranslations("Common");
  const [replying, setReplying] = useState(false);
  // Same rule as the comment form below: a `members` space needs a signed-in user to reply.
  const canReply = mode !== "closed" && (mode === "everyone" || !!user);

  return (
    <div className="border-b border-border py-5 last:border-0">
      <CommentBody comment={comment} />
      {canReply && (
        <button type="button" onClick={() => setReplying((v) => !v)} className="mt-2 text-[13px] text-primary hover:underline">
          {replying ? tc("cancel") : t("reply")}
        </button>
      )}
      <ReportComment comment={comment} />
      {replying && (
        <div className="mt-3">
          <CommentForm
            postId={postId}
            parentId={comment.id}
            mode={mode}
            turnstileSiteKey={turnstileSiteKey}
            onPosted={(c) => {
              onPosted(c);
              setReplying(false);
            }}
            onCancel={() => setReplying(false)}
          />
        </div>
      )}
      {replies.length > 0 && (
        <div className="mt-4 ml-4 space-y-4 border-l border-border pl-4">
          {replies.map((reply) => (
            <div key={reply.id}>
              <CommentBody comment={reply} />
              <ReportComment comment={reply} />
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

/** Post comments (mockup 1a). It shows a title with the count, a policy line,
 * the form or sign-in prompts, and the list with one level of replies. */
export function CommentsSection({ postId, mode }: { postId: string; mode: CommentsMode }) {
  const { user } = useAuth();
  const nonce = useNonce();
  const t = useTranslations("CommentsSection");
  const tc = useTranslations("Common");
  const [comments, setComments] = useState<Comment[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [turnstileSiteKey, setTurnstileSiteKey] = useState<string | null>(null);
  const [readerSignup, setReaderSignup] = useState(false);
  const [pendingNotice, setPendingNotice] = useState(false);

  useEffect(() => {
    api.comments
      .listApproved(postId)
      .then(setComments)
      .catch((err) => setError(err instanceof ApiClientError ? err.message : tc("unexpectedError")));
  }, [postId, tc]);

  useEffect(() => {
    if (mode === "closed") return;
    api.config
      .get()
      .then((config) => {
        if (mode === "everyone") setTurnstileSiteKey(config.turnstile_site_key);
        setReaderSignup(config.reader_signup_enabled === true);
      })
      .catch(() => undefined);
  }, [mode]);

  const { topLevel, repliesByParent } = useMemo(() => {
    const top: Comment[] = [];
    const byParent = new Map<string, Comment[]>();
    for (const c of comments ?? []) {
      if (c.parent_id === null) {
        top.push(c);
      } else {
        const list = byParent.get(c.parent_id) ?? [];
        list.push(c);
        byParent.set(c.parent_id, list);
      }
    }
    return { topLevel: top, repliesByParent: byParent };
  }, [comments]);

  function handlePosted(comment: Comment) {
    // Anonymous comments stay in moderation (pending). They do not appear
    // in the list at once, because the list shows only approved comments.
    // A pending comment (reader or anonymous) waits for moderation: say so.
    if (comment.status === "pending") setPendingNotice(true);
    if (comment.status === "approved") {
      setComments((prev) => [...(prev ?? []), comment]);
    }
  }

  const policy = mode === "closed" ? t("policyClosed") : mode === "members" ? t("policyMembers") : t("policyEveryone");

  return (
    <section className="mt-16 border-t border-border pt-8">
      <div className="mb-5 flex flex-wrap items-baseline justify-between gap-2">
        <h2 className="font-serif text-2xl text-foreground">
          {t("title")}
          {comments !== null && <span className="text-muted"> · {comments.length}</span>}
        </h2>
        <span className="text-[13px] text-muted">{policy}</span>
      </div>
      {mode === "everyone" && (
        <Script
          src="https://challenges.cloudflare.com/turnstile/v0/api.js"
          strategy="lazyOnload"
          async
          defer
          nonce={nonce ?? undefined}
        />
      )}
      {error && <Alert kind="error">{error}</Alert>}

      {mode === "members" && !user && (
        <p className="rounded-xl border border-border bg-surface px-4 py-3 text-sm text-muted">
          <Link href="/login" className="font-medium text-primary no-underline hover:underline">
            {t("signIn")}
          </Link>
          {readerSignup && (
            <>
              {" "}
              {t("orSignUp")}{" "}
              <Link href="/register" className="font-medium text-primary no-underline hover:underline">
                {t("signUp")}
              </Link>
            </>
          )}{" "}
          {t("toComment")}
        </p>
      )}

      {pendingNotice && (
        <div className="mb-4" role="status">
          <Alert kind="info">{t("pendingNotice")}</Alert>
        </div>
      )}

      {mode !== "closed" && (mode === "everyone" || user) && (
        <div className="mb-8">
          <CommentForm postId={postId} parentId={null} mode={mode} turnstileSiteKey={turnstileSiteKey} onPosted={handlePosted} />
        </div>
      )}

      {comments !== null && topLevel.length === 0 && <p className="text-sm text-muted">{t("none")}</p>}

      <div>
        {topLevel.map((comment) => (
          <CommentItem
            key={comment.id}
            comment={comment}
            replies={repliesByParent.get(comment.id) ?? []}
            postId={postId}
            mode={mode}
            turnstileSiteKey={turnstileSiteKey}
            onPosted={handlePosted}
          />
        ))}
      </div>
    </section>
  );
}
