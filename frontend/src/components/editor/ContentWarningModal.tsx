"use client";

import { useTranslations } from "next-intl";
import { useState } from "react";

import { Button } from "@/components/ui/Button";
import { SENSITIVITY_CATEGORY_GROUPS, type SensitivityCategory } from "@/lib/content-media";

interface ContentWarningModalProps {
  initialCategories: SensitivityCategory[];
  onSave: (categories: SensitivityCategory[]) => void;
  onClose: () => void;
}

/** "Add a content warning" modal, in the Bluesky style (CLAUDE.md #3).
 * It is used for images in the post body (SensitiveImageNodeView) and for
 * the cover image (CoverImageUpload). */
export function ContentWarningModal({ initialCategories, onSave, onClose }: ContentWarningModalProps) {
  const t = useTranslations("ContentWarningModal");
  const tSensitivity = useTranslations("SensitivityCategories");
  const [selected, setSelected] = useState<Set<SensitivityCategory>>(new Set(initialCategories));

  function toggle(category: SensitivityCategory) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(category)) next.delete(category);
      else next.add(category);
      return next;
    });
  }

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-foreground/40 p-4"
      onClick={onClose}
      role="presentation"
    >
      <div
        className="w-full max-w-sm rounded-2xl border border-border bg-background p-5 shadow-lg"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-modal="true"
      >
        <h2 className="font-serif text-lg text-foreground">{t("title")}</h2>
        <p className="mt-1 text-sm text-muted">
          {t("description")}
        </p>
        {SENSITIVITY_CATEGORY_GROUPS.map((group) => (
          <fieldset key={group.headingKey} className="mt-4">
            <legend className="mb-2 text-sm font-medium text-foreground">{tSensitivity(group.headingKey)}</legend>
            <div className="space-y-1 rounded-lg border border-border">
              {group.categories.map((category) => (
                <label
                  key={category}
                  className="flex cursor-pointer items-center gap-2 border-b border-border px-3 py-2 text-sm text-foreground last:border-b-0"
                >
                  <input
                    type="checkbox"
                    checked={selected.has(category)}
                    onChange={() => toggle(category)}
                  />
                  {tSensitivity(category)}
                </label>
              ))}
            </div>
          </fieldset>
        ))}
        <div className="mt-5 flex justify-end">
          <Button
            type="button"
            onClick={() => {
              onSave(Array.from(selected));
              onClose();
            }}
          >
            {t("done")}
          </Button>
        </div>
      </div>
    </div>
  );
}
