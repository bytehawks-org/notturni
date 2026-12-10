"use client";

import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";

import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { CustomField, CustomFieldValues } from "@/lib/types";

interface CustomFieldsPanelProps {
  blogSlug: string;
  /** Existing post: its values are loaded. Absent for a new post. */
  postId?: string;
  value: CustomFieldValues | null;
  /** Called once the fields are loaded (every key, empty values as "") and at each edit. */
  onChange: (values: CustomFieldValues) => void;
}

const inputClass =
  "rounded-lg border border-border bg-background px-3 py-2 text-sm text-foreground focus:outline-none focus:ring-2 focus:ring-primary/40";

/** Custom fields of the Space (module `custom_fields`) in the post editor. It shows nothing if the
 * Space has no fields or the module is off; in that case `onChange` is never called and the parent
 * leaves `custom_fields` out of the request. */
export function CustomFieldsPanel({ blogSlug, postId, value, onChange }: CustomFieldsPanelProps) {
  const { authFetch } = useAuth();
  const t = useTranslations("CustomFieldsPanel");
  const [fields, setFields] = useState<CustomField[]>([]);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        let list: CustomField[];
        let stored: CustomFieldValues = {};
        if (postId) {
          const res = await authFetch((token) => api.customFields.values(token, postId));
          list = res.fields;
          stored = res.values;
        } else {
          list = await authFetch((token) => api.customFields.list(token, blogSlug));
        }
        if (cancelled || list.length === 0) return;
        setFields(list);
        const initial: CustomFieldValues = {};
        for (const f of list) {
          const v = stored[f.key];
          initial[f.key] = v === undefined || v === null ? "" : f.field_type === "number" ? String(v) : v;
        }
        onChange(initial);
      } catch {
        // module off or no access: no panel
      }
    })();
    return () => {
      cancelled = true;
    };
    // `onChange` is a state setter of the parent: load once per post
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [authFetch, blogSlug, postId]);

  if (fields.length === 0 || value === null) return null;

  const set = (key: string, v: CustomFieldValues[string]) => onChange({ ...value, [key]: v });

  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="mb-1 text-[11px] font-medium uppercase tracking-wide text-muted">{t("title")}</legend>
      {fields.map((f) => {
        const id = `custom-field-${f.key}`;
        const current = value[f.key];
        const text = typeof current === "string" ? current : current === null || current === undefined ? "" : String(current);
        let control;
        switch (f.field_type) {
          case "textarea":
            control = <textarea id={id} rows={4} value={text} onChange={(e) => set(f.key, e.target.value)} maxLength={10000} className={inputClass} />;
            break;
          case "boolean":
            control = (
              <select
                id={id}
                value={current === true ? "true" : current === false ? "false" : ""}
                onChange={(e) => set(f.key, e.target.value === "" ? "" : e.target.value === "true")}
                className={inputClass}
              >
                <option value="">{t("empty")}</option>
                <option value="true">{t("yes")}</option>
                <option value="false">{t("no")}</option>
              </select>
            );
            break;
          case "select":
            control = (
              <select id={id} value={text} onChange={(e) => set(f.key, e.target.value)} className={inputClass}>
                <option value="">{t("empty")}</option>
                {f.options.map((o) => (
                  <option key={o} value={o}>
                    {o}
                  </option>
                ))}
              </select>
            );
            break;
          default:
            control = (
              <input
                id={id}
                type={f.field_type === "text" ? "text" : f.field_type}
                step={f.field_type === "number" ? "any" : undefined}
                value={text}
                onChange={(e) => set(f.key, e.target.value)}
                maxLength={f.field_type === "url" ? 2000 : f.field_type === "text" ? 500 : undefined}
                className={inputClass}
              />
            );
        }
        return (
          <div key={f.id} className="flex flex-col gap-1">
            <label htmlFor={id} className="flex items-center justify-between gap-2 text-xs font-medium text-foreground">
              <span>{f.label}</span>
              {!f.public && <span className="text-[10px] uppercase tracking-wide text-muted">{t("private")}</span>}
            </label>
            {control}
            {f.help && <span className="text-xs text-muted">{f.help}</span>}
          </div>
        );
      })}
    </fieldset>
  );
}
