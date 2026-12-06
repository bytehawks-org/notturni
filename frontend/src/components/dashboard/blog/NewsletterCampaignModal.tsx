"use client";

import { useTranslations } from "next-intl";
import { useState, type FormEvent } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { FieldHelp, FieldGroup, Input, Label } from "@/components/ui/Field";
import { RichTextEditor } from "@/components/editor/RichTextEditorLazy";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { NewsletterCampaign } from "@/lib/types";

import { errorMessage } from "./shared";

/** Converts `scheduled_at` (UTC, from the backend) to a local value for a
 * `datetime-local` input. That input expects the browser time zone, without offset. */
function toLocalInputValue(iso: string): string {
  const date = new Date(iso);
  const localMs = date.getTime() - date.getTimezoneOffset() * 60000;
  return new Date(localMs).toISOString().slice(0, 16);
}

/** New manual campaign (backend `CampaignCreateRequest`), or edit of a
 * campaign that is already scheduled (`editingCampaign`, backend `CampaignUpdateRequest`).
 * Editing is allowed only while `status === "scheduled"`. Otherwise the backend returns 409.
 * A null `blogSlug` calls the platform digest endpoint (`/admin/newsletter/campaigns`, admin only).
 * A set `blogSlug` calls the blog endpoint. The same form serves both contexts
 * (blog dashboard and admin/newsletter). */
export function NewsletterCampaignModal({
  open,
  blogSlug,
  editingCampaign,
  onCancel,
  onCreated,
}: {
  open: boolean;
  blogSlug: string | null;
  editingCampaign?: NewsletterCampaign | null;
  onCancel: () => void;
  onCreated: () => void;
}) {
  const { authFetch } = useAuth();
  const t = useTranslations("NewsletterCampaignModal");
  const tc = useTranslations("Common");
  const [subject, setSubject] = useState(editingCampaign?.subject ?? "");
  const [bodyMarkdown, setBodyMarkdown] = useState(editingCampaign?.body_markdown ?? "");
  const [scheduledAt, setScheduledAt] = useState(
    editingCampaign?.scheduled_at ? toLocalInputValue(editingCampaign.scheduled_at) : ""
  );
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    // RichTextEditor is not a native control. It gets no automatic HTML
    // "required" validation, unlike the <textarea> it replaces. The check must be done here.
    if (!bodyMarkdown.trim()) {
      setError(t("bodyRequired"));
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      const scheduled_at = scheduledAt ? new Date(scheduledAt).toISOString() : null;
      if (editingCampaign) {
        await authFetch((token) =>
          blogSlug
            ? api.newsletter.updateBlogCampaign(token, blogSlug, editingCampaign.id, {
                subject,
                body_markdown: bodyMarkdown,
                scheduled_at,
              })
            : api.newsletter.updateAdminCampaign(token, editingCampaign.id, {
                subject,
                body_markdown: bodyMarkdown,
                scheduled_at,
              })
        );
      } else {
        const payload = { subject, body_markdown: bodyMarkdown, scheduled_at };
        await authFetch((token) =>
          blogSlug ? api.newsletter.createBlogCampaign(token, blogSlug, payload) : api.newsletter.createAdminCampaign(token, payload)
        );
        setSubject("");
        setBodyMarkdown("");
        setScheduledAt("");
      }
      onCreated();
    } catch (err) {
      setError(errorMessage(err, tc("unexpectedError")));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-[rgb(10_10_12/0.55)] p-4" role="dialog" aria-modal="true">
      <form
        onSubmit={handleSubmit}
        className="flex max-h-[90vh] w-full max-w-2xl flex-col gap-3 overflow-y-auto rounded-xl border border-border bg-surface p-6 text-sm shadow-soft"
      >
        <h2 className="font-serif text-xl">{editingCampaign ? t("editTitle") : t("title")}</h2>

        <FieldGroup className="mb-0">
          <Label htmlFor="campaign-subject">{t("subject")}</Label>
          <Input
            id="campaign-subject"
            required
            value={subject}
            onChange={(e) => setSubject(e.target.value)}
          />
        </FieldGroup>

        <FieldGroup className="mb-0">
          <Label>{t("body")}</Label>
          <RichTextEditor
            value={bodyMarkdown}
            onChange={setBodyMarkdown}
            blogSlug={blogSlug ?? undefined}
            authFetch={authFetch}
            placeholder={t("bodyPlaceholder")}
            stickyToolbar={false}
          />
          <FieldHelp id="newsletter-body-help">{t("bodyHint")}</FieldHelp>
        </FieldGroup>

        <FieldGroup className="mb-0">
          <Label htmlFor="campaign-scheduled-at">{t("scheduledAt")}</Label>
          <Input
            id="campaign-scheduled-at"
            type="datetime-local"
            value={scheduledAt}
            onChange={(e) => setScheduledAt(e.target.value)}
            aria-describedby="campaign-scheduled-at-help"
          />
          <FieldHelp id="campaign-scheduled-at-help">{t("scheduledAtHint")}</FieldHelp>
        </FieldGroup>

        {error && <Alert kind="error">{error}</Alert>}

        <div className="mt-1.5 flex justify-end gap-2">
          <Button type="button" variant="secondary" size="sm" onClick={onCancel}>
            {tc("cancel")}
          </Button>
          <Button type="submit" size="sm" disabled={submitting}>
            {submitting ? t("creating") : editingCampaign ? tc("save") : t("create")}
          </Button>
        </div>
      </form>
    </div>
  );
}
