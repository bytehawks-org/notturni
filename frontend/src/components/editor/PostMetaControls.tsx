"use client";

import { useTranslations } from "next-intl";

import { SegmentedControl } from "@/components/ui/Controls";
import { COMMENTS_MODES, type CommentsMode } from "@/lib/types";

function RailLabel({ children }: { children: React.ReactNode }) {
  return <span className="mb-1.5 block text-xs font-semibold uppercase tracking-[.04em] text-muted">{children}</span>;
}

// SegmentedControl expects a string value. Here "inherit" stands for the API `null`
// (inherit from the blog). These components translate it at their edges, so the caller never sees it.
const INHERIT = "inherit" as const;

/** Override of Blog.comments_mode for the current post only. It has the same tri-state
 * semantics as PostCommentsModeSelect, but it is a segmented control (the status control style)
 * instead of a <select>. */
export function PostCommentsModeControl({
  value,
  onChange,
}: {
  value: CommentsMode | null;
  onChange: (value: CommentsMode | null) => void;
}) {
  const t = useTranslations("PostEditorPage");
  const options = [
    { value: INHERIT as string, label: t("commentsShort.inherit") },
    ...COMMENTS_MODES.map((m) => ({ value: m as string, label: t(`commentsShort.${m}`) })),
  ];
  return (
    <div>
      <RailLabel>{t("comments")}</RailLabel>
      <SegmentedControl
        value={value ?? INHERIT}
        options={options}
        onChange={(v) => onChange(v === INHERIT ? null : (v as CommentsMode))}
      />
    </div>
  );
}

export type NewPostStatus = "draft" | "review" | "published";

/** Status chosen for a post that does not exist yet (dashboard/blogs/[slug]/posts/new).
 * Unlike PostStatusControl, it makes no API transitions, because the post does not exist yet.
 * It only records the choice that NewPostPage applies after it creates the draft
 * (submit-for-review or publish, chained to the POST). */
export function NewPostStatusControl({ value, onChange }: { value: NewPostStatus; onChange: (v: NewPostStatus) => void }) {
  const t = useTranslations("Editor");
  const ts = useTranslations("Status");
  const options: { value: NewPostStatus; label: string }[] = [
    { value: "draft", label: ts("draft") },
    { value: "review", label: ts("review") },
    { value: "published", label: t("publishNow") },
  ];
  return (
    <div className="flex flex-col gap-2">
      <RailLabel>{t("status")}</RailLabel>
      <SegmentedControl value={value} options={options} onChange={onChange} />
    </div>
  );
}

/** Override of Blog.search_indexing_enabled and Blog.ai_crawling_enabled for the current post only.
 * It cannot reopen a crawler that the blog already excluded. It can only restrict it further
 * (app/domain/seo.py). It is a segmented control. */
export function PostCrawlingControl({
  label,
  value,
  onChange,
}: {
  label: string;
  value: boolean | null;
  onChange: (value: boolean | null) => void;
}) {
  const t = useTranslations("PostEditorPage");
  const options = [
    { value: INHERIT as string, label: t("inheritBlog") },
    { value: "allow", label: t("allow") },
    { value: "block", label: t("block") },
  ];
  return (
    <div>
      <RailLabel>{label}</RailLabel>
      <SegmentedControl
        value={value === null ? INHERIT : value ? "allow" : "block"}
        options={options}
        onChange={(v) => onChange(v === INHERIT ? null : v === "allow")}
      />
    </div>
  );
}

/** Reading password of the post. `value`: `undefined` = unchanged, `null` = removed at the next save, a string =
 * new password at the next save. The password itself is never read back: only `protectedNow`. */
export function PostPasswordControl({
  protectedNow,
  value,
  onChange,
}: {
  protectedNow: boolean;
  value: string | null | undefined;
  onChange: (value: string | null | undefined) => void;
}) {
  const t = useTranslations("PostEditorPage");
  const status =
    value === null
      ? t("passwordWillBeRemoved")
      : typeof value === "string" && value.length > 0
        ? t("passwordWillBeSet")
        : protectedNow
          ? t("passwordActive")
          : t("passwordNone");
  return (
    <div>
      <RailLabel>{t("password")}</RailLabel>
      <p className="mb-1.5 text-[13px] text-muted">{status}</p>
      <input
        type="password"
        autoComplete="new-password"
        minLength={4}
        maxLength={200}
        value={typeof value === "string" ? value : ""}
        onChange={(e) => onChange(e.target.value === "" ? undefined : e.target.value)}
        placeholder={protectedNow ? t("passwordNewPlaceholder") : t("passwordPlaceholder")}
        aria-label={t("password")}
        className="w-full rounded-lg border border-border bg-background px-3 py-2 text-sm text-foreground focus:outline-none focus:ring-2 focus:ring-primary/40"
      />
      {protectedNow && value !== null && (
        <button type="button" onClick={() => onChange(null)} className="mt-1.5 text-[13px] text-danger hover:underline">
          {t("passwordRemove")}
        </button>
      )}
      {value === null && (
        <button type="button" onClick={() => onChange(undefined)} className="mt-1.5 text-[13px] text-muted hover:underline">
          {t("passwordKeep")}
        </button>
      )}
      <p className="mt-1.5 text-[12px] text-muted">{t("passwordHint")}</p>
    </div>
  );
}
