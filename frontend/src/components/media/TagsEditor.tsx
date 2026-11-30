import { useTranslations } from "next-intl";
import { useId, useState } from "react";

import { MAX_MEDIA_TAGS, addMediaTag } from "./media-view";

export interface TagsEditorProps {
  /** Own tags of the image, editable. */
  own: string[];
  /** Tags inherited from the posts that use the image, shown read-only. */
  inherited: string[];
  onChange: (tags: string[]) => void;
  disabled?: boolean;
}

/**
 * Editor for the own tags of one image: up to MAX_MEDIA_TAGS chips, added with Enter or a comma.
 * Inherited tags are listed below and cannot be changed here.
 */
export function TagsEditor({ own, inherited, onChange, disabled = false }: TagsEditorProps) {
  const t = useTranslations("MediaManager");
  const inputId = useId();
  const hintId = useId();
  const [draft, setDraft] = useState("");
  const full = own.length >= MAX_MEDIA_TAGS;

  /** Adds the draft when it is a new valid tag. Keeps the draft otherwise, so the user can correct it. */
  function commit() {
    const next = addMediaTag(own, draft);
    if (next === own) return;
    onChange(next);
    setDraft("");
  }

  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={inputId} className="text-xs font-semibold uppercase tracking-[.04em] text-muted">
        {t("tags")}
      </label>
      {own.length > 0 && (
        <ul aria-label={t("tagsList")} className="flex flex-wrap gap-1.5">
          {own.map((tag) => (
            <li key={tag} className="flex items-center gap-1 rounded-full border border-border bg-background px-2 py-0.5 text-[13px]">
              <span>{tag}</span>
              <button
                type="button"
                disabled={disabled}
                onClick={() => onChange(own.filter((x) => x !== tag))}
                aria-label={t("removeTag", { tag })}
                className="rounded text-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary disabled:opacity-50"
              >
                ✕
              </button>
            </li>
          ))}
        </ul>
      )}
      <input
        id={inputId}
        type="text"
        value={draft}
        disabled={disabled || full}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === ",") {
            e.preventDefault();
            commit();
          }
        }}
        onBlur={commit}
        placeholder={full ? t("tagsLimit", { max: MAX_MEDIA_TAGS }) : t("tagsPlaceholder")}
        aria-describedby={hintId}
        className="rounded-lg border border-border bg-background px-3 py-2 text-sm text-foreground focus:border-primary focus:outline-none disabled:opacity-60"
      />
      <span id={hintId} className="text-[13px] text-muted">
        {t("tagsHint", { max: MAX_MEDIA_TAGS })}
      </span>
      {inherited.length > 0 && (
        <div className="flex flex-col gap-1 pt-1">
          <span className="text-[13px] text-muted">{t("inheritedTags")}</span>
          <ul aria-label={t("inheritedTags")} className="flex flex-wrap gap-1.5">
            {inherited.map((tag) => (
              <li key={tag} className="rounded-full bg-surface px-2 py-0.5 text-[13px] text-muted">
                {tag}
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
