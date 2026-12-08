"use client";

import { useLocale, useTranslations } from "next-intl";
import Link from "next/link";
import { useState, type FormEvent } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { RichTextEditor } from "@/components/editor/RichTextEditorLazy";
import { languageName } from "@/lib/languages";
import type { PostNote } from "@/lib/types";

interface TranslationsBarProps {
  currentId: string;
  currentLocale: string;
  /** Absent for platform pages (not tied to a blog). In that case the translation
   * editor loads neither images nor @mentions. See the optional `blogSlug` prop of
   * RichTextEditor. */
  blogSlug?: string;
  /** Only the publicly visible translations (the endpoint filters them this way).
   * For this reason the original always shows separately. If it is a draft, it does not
   * appear in this list, not even as itself. Posts and pages have the same shape
   * (id, locale, slug). The publication status is not needed here. */
  translations: { id: string; locale: string; slug: string }[];
  /** Dashboard editor link for an existing translation. It varies by post, blog page
   * or platform page. Each one has its own path in the app router. */
  hrefFor: (id: string) => string;
  /** Fallback languages of the profile (dashboard/profile). They fill the language
   * picker below, so the user does not have to type the code by hand. */
  suggestedLocales: string[];
  authFetch: <T>(fn: (token: string) => Promise<T>) => Promise<T>;
  /** Footnotes (CLAUDE.md #1). Only for posts, never for static pages. When absent,
   * the form turns off the note handling. */
  withNotes?: boolean;
  /** Optional subtitle field (posts only). When absent, the form hides it. */
  withSubtitle?: boolean;
  onAddTranslation: (payload: {
    slug: string;
    locale: string;
    title: string;
    subtitle?: string;
    content: string;
    notes?: PostNote[];
  }) => Promise<void>;
}

/** Light row, without a box. It shows the languages already translated as pills, plus
 * a form that opens to add a new one. See fika.bar for the style reference. It is shared
 * by posts and static pages (blog and platform). See their editors in frontend/src/app. */
export function TranslationsBar({
  currentId,
  currentLocale,
  blogSlug,
  translations,
  hrefFor,
  suggestedLocales,
  authFetch,
  withNotes = true,
  withSubtitle = false,
  onAddTranslation,
}: TranslationsBarProps) {
  const t = useTranslations("TranslationsBar");
  const uiLocale = useLocale();
  const localeName = (locale: string) => languageName(locale, uiLocale);
  const otherTranslations = translations.filter((tr) => tr.id !== currentId);
  const alreadyUsed = new Set([currentLocale, ...otherTranslations.map((t) => t.locale)]);
  const availableSuggestions = suggestedLocales.filter((l) => !alreadyUsed.has(l));
  const [adding, setAdding] = useState(false);
  const [trLocale, setTrLocale] = useState("");
  const [trSlug, setTrSlug] = useState("");
  const [trTitle, setTrTitle] = useState("");
  const [trSubtitle, setTrSubtitle] = useState("");
  const [trContent, setTrContent] = useState("");
  const [trNotes, setTrNotes] = useState<PostNote[]>([]);
  const [trError, setTrError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const tc = useTranslations("Common");

  async function handleAdd(event: FormEvent) {
    event.preventDefault();
    setTrError(null);
    setSubmitting(true);
    try {
      await onAddTranslation({
        slug: trSlug,
        locale: trLocale,
        title: trTitle,
        // Optional: omitted when empty.
        ...(withSubtitle && trSubtitle ? { subtitle: trSubtitle } : {}),
        content: trContent,
        ...(withNotes ? { notes: trNotes } : {}),
      });
    } catch (err) {
      setTrError(err instanceof Error ? err.message : tc("unexpectedError"));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="mt-10 border-t border-border/60 pt-6">
      <div className="flex flex-wrap items-center gap-x-1.5 gap-y-2 text-sm">
        <span className="text-muted">{t("alsoIn")}</span>
        <span className="text-foreground underline underline-offset-4">{localeName(currentLocale)}</span>
        {otherTranslations.map((tr) => (
          <span key={tr.id} className="flex items-center gap-1.5">
            <span className="text-border">·</span>
            <Link href={hrefFor(tr.id)} className="text-foreground/70 hover:text-primary">
              {localeName(tr.locale)} ✓
            </Link>
          </span>
        ))}
        {!adding && (
          <button
            type="button"
            onClick={() => setAdding(true)}
            className="ml-1 text-primary hover:underline"
          >
            {t("addLanguage")}
          </button>
        )}
      </div>

      {adding && (
        <form onSubmit={handleAdd} className="mt-6">
          <div className="mb-4 flex flex-wrap items-center gap-4">
            {availableSuggestions.length > 0 ? (
              <select
                required
                value={trLocale}
                onChange={(e) => setTrLocale(e.target.value)}
                className="rounded-md border border-border bg-background px-3 py-1.5 text-sm text-foreground focus:outline-none focus:ring-2 focus:ring-primary/40"
              >
                <option value="" disabled>
                  {t("languagePlaceholder")}
                </option>
                {availableSuggestions.map((code) => (
                  <option key={code} value={code}>
                    {localeName(code)}
                  </option>
                ))}
                <option value="__other__">{t("otherLanguage")}</option>
              </select>
            ) : null}
            {(availableSuggestions.length === 0 || trLocale === "__other__") && (
              <input
                required
                maxLength={2}
                minLength={2}
                placeholder={t("languageInputPlaceholder")}
                value={trLocale === "__other__" ? "" : trLocale}
                onChange={(e) => setTrLocale(e.target.value.toLowerCase())}
                className="w-32 border-0 border-b border-border bg-transparent py-1 text-sm text-foreground placeholder:text-muted focus:border-primary focus:outline-none"
              />
            )}
            <input
              required
              placeholder={t("slugPlaceholder")}
              value={trSlug}
              onChange={(e) => setTrSlug(e.target.value)}
              className="w-48 border-0 border-b border-border bg-transparent py-1 text-sm text-foreground placeholder:text-muted focus:border-primary focus:outline-none"
            />
          </div>
          <input
            required
            placeholder={t("titlePlaceholder")}
            value={trTitle}
            onChange={(e) => setTrTitle(e.target.value)}
            className="mb-4 w-full border-0 bg-transparent font-serif text-2xl font-semibold text-foreground placeholder:text-muted focus:outline-none"
          />
          {withSubtitle && (
            <input
              value={trSubtitle}
              onChange={(e) => setTrSubtitle(e.target.value)}
              maxLength={255}
              placeholder={t("subtitlePlaceholder")}
              aria-label={t("subtitleLabel")}
              className="mb-4 w-full border-0 bg-transparent font-serif text-lg italic text-muted placeholder:text-muted focus:outline-none"
            />
          )}
          <RichTextEditor
            value={trContent}
            onChange={setTrContent}
            blogSlug={blogSlug}
            authFetch={authFetch}
            notes={withNotes ? trNotes : undefined}
            onNotesChange={withNotes ? setTrNotes : undefined}
            stickyToolbar={false}
          />
          {trError && (
            <div className="mt-4">
              <Alert kind="error">{trError}</Alert>
            </div>
          )}
          <div className="mt-4 flex gap-3">
            <Button type="submit" disabled={submitting}>
              {submitting ? t("creating") : t("createTranslation")}
            </Button>
            <Button type="button" variant="ghost" onClick={() => setAdding(false)}>
              {t("cancel")}
            </Button>
          </div>
        </form>
      )}
    </div>
  );
}
