"use client";

import { useTranslations } from "next-intl";
import { useState } from "react";

import { Button } from "@/components/ui/Button";
import { SegmentedControl } from "@/components/ui/Controls";
import { displayPostStatus, type DisplayPostStatus } from "@/lib/post-status";
import type { Post } from "@/lib/types";

/** Mockup 1d: three-way post status (Draft · Review · Publish) plus scheduling.
 * Transitions the backend offers: draft to review (`submit-for-review`), review to draft
 * (`return-to-draft`), and any status to published now or to a future date (`publish` with `published_at`). */
export function PostStatusControl({
  post,
  onChangeStatus,
  onPublish,
}: {
  post: Pick<Post, "status" | "published_at">;
  onChangeStatus: (target: "draft" | "review") => Promise<void>;
  onPublish: (publishedAt?: string) => Promise<void>;
}) {
  const t = useTranslations("Editor");
  const ts = useTranslations("Status");
  const status = displayPostStatus(post);
  const [scheduling, setScheduling] = useState(false);
  const [when, setWhen] = useState("");
  // Lower bound of the picker (now + 5 min), computed once.
  const [minWhen] = useState(() => new Date(Date.now() + 5 * 60 * 1000).toISOString().slice(0, 16));
  const [busy, setBusy] = useState(false);

  async function run(fn: () => Promise<void>) {
    setBusy(true);
    try {
      await fn();
    } finally {
      setBusy(false);
    }
  }

  const options: { value: DisplayPostStatus; label: string }[] = [
    { value: "draft", label: ts("draft") },
    { value: "review", label: ts("review") },
    { value: "published", label: status === "published" ? ts("published") : status === "scheduled" ? ts("scheduled") : t("publishNow") },
  ];

  // The "scheduled" status has no option of its own in the control. It shows "published"
  // as selected (see `status === "scheduled" ? ...` below). The comparison in onChange must
  // use the same normalization. Otherwise, clicking the selected option while the post is
  // scheduled was not recognized as "no change". It published the post at once instead of doing nothing.
  const selected = status === "scheduled" ? "published" : status;

  return (
    <div className="flex flex-col gap-2">
      <span className="text-xs font-semibold uppercase tracking-[.04em] text-muted">{t("status")}</span>
      <SegmentedControl
        value={selected}
        options={options}
        onChange={(v) => {
          if (busy || v === selected) return;
          if (v === "published") void run(() => onPublish());
          else void run(() => onChangeStatus(v === "review" ? "review" : "draft"));
        }}
      />
      {status === "scheduled" && post.published_at && (
        <span className="text-[13px] text-muted">{t("scheduledFor", { date: new Date(post.published_at).toLocaleString() })}</span>
      )}
      {status !== "published" && (
        <div className="flex flex-col gap-2">
          {!scheduling ? (
            <button type="button" onClick={() => setScheduling(true)} className="self-start text-[13px] text-primary hover:underline">
              {status === "scheduled" ? t("reschedule") : t("schedule")}
            </button>
          ) : (
            <div className="flex flex-col gap-2 rounded-lg border border-border bg-surface p-2.5">
              <input
                type="datetime-local"
                value={when}
                min={minWhen}
                onChange={(e) => setWhen(e.target.value)}
                className="rounded-md border border-border bg-background px-2 py-1.5 text-sm text-foreground focus:outline-none focus:border-primary"
              />
              <div className="flex gap-2">
                <Button
                  size="sm"
                  disabled={busy || !when}
                  onClick={() =>
                    run(async () => {
                      await onPublish(new Date(when).toISOString());
                      setScheduling(false);
                    })
                  }
                >
                  {t("confirmSchedule")}
                </Button>
                <Button size="sm" variant="secondary" onClick={() => setScheduling(false)}>
                  {t("cancel")}
                </Button>
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
