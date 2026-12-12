"use client";

import { useTranslations } from "next-intl";

import type { PostContentKind } from "@/lib/types";

/** Nature of a post in a blog with its integrated wiki: article (home, feed, RSS, publications) or wiki
 * page (index of the wiki, revisions, `[[links]]`). In an existing post the change applies to all its
 * translations. Not shown in wiki and docs Spaces, where every post is a page. */
export function ContentKindSelect({ value, onChange }: { value: PostContentKind; onChange: (v: PostContentKind) => void }) {
  const t = useTranslations("ContentKindSelect");
  return (
    <fieldset className="flex flex-col gap-1">
      <legend className="mb-1 text-[11px] font-medium uppercase tracking-wide text-muted">{t("label")}</legend>
      <div className="flex gap-2">
        {(["article", "wiki"] as const).map((kind) => (
          <label
            key={kind}
            className={`flex flex-1 cursor-pointer items-center justify-center rounded-lg border px-3 py-2 text-sm font-medium transition ${
              value === kind ? "border-primary bg-primary/10 text-foreground" : "border-border text-muted hover:border-primary/50"
            }`}
          >
            <input type="radio" name="content_kind" value={kind} checked={value === kind} onChange={() => onChange(kind)} className="sr-only" />
            {t(kind)}
          </label>
        ))}
      </div>
      <span className="text-xs text-muted">{t(`hint.${value}`)}</span>
    </fieldset>
  );
}
