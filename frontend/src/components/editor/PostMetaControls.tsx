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
