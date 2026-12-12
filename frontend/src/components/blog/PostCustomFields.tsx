import { getLocale, getTranslations } from "next-intl/server";

import { formatDate } from "@/lib/format";
import type { PublicCustomField } from "@/lib/types";

/** Text of a value for the readers: dates in the locale, yes/no, numbers with the locale separators. */
export function displayValue(field: PublicCustomField, locale: string, yesNo: { yes: string; no: string }): string {
  const { value } = field;
  switch (field.field_type) {
    case "boolean":
      return value === true ? yesNo.yes : yesNo.no;
    case "date":
      // midday UTC: the calendar day does not move with the time zone
      return typeof value === "string" ? formatDate(`${value}T12:00:00Z`, locale) : String(value);
    case "number":
      return typeof value === "number" ? new Intl.NumberFormat(locale).format(value) : String(value);
    default:
      return String(value);
  }
}

/** Public custom fields of a post (module `custom_fields`), as a definition list. */
export async function PostCustomFields({ fields }: { fields?: PublicCustomField[] }) {
  if (!fields || fields.length === 0) return null;
  const t = await getTranslations("PostCustomFields");
  const locale = await getLocale();
  const yesNo = { yes: t("yes"), no: t("no") };
  return (
    <section aria-label={t("title")} className="rounded-xl border border-border bg-surface px-5 py-4">
      <dl className="grid grid-cols-1 gap-x-6 gap-y-2 text-[15px] sm:grid-cols-[minmax(8rem,auto)_1fr]">
        {fields.map((f) => (
          <div key={f.key} className="contents">
            <dt className="font-mono text-[11px] uppercase tracking-[.08em] text-muted sm:pt-1">{f.label}</dt>
            <dd className={f.field_type === "textarea" ? "whitespace-pre-line text-foreground" : "text-foreground"}>
              {f.field_type === "url" && typeof f.value === "string" ? (
                <a href={f.value} rel="nofollow ugc noopener noreferrer" target="_blank" className="break-all">
                  {f.value}
                </a>
              ) : (
                displayValue(f, locale, yesNo)
              )}
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
