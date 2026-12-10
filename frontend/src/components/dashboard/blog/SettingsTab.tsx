"use client";

import { useLocale, useTranslations } from "next-intl";
import { useCallback, useEffect, useState, type FormEvent } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle, SectionLabel } from "@/components/ui/Card";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { SegmentedControl, Toggle } from "@/components/ui/Controls";
import { FieldGroup, FieldHelp, Input, Label, TextArea } from "@/components/ui/Field";
import { useToast } from "@/components/ui/Toast";
import { useSiteFlags } from "@/components/SiteConfigProvider";
import { CoverImageUpload } from "@/components/editor/CoverImageUpload";
import { FaviconUpload } from "@/components/dashboard/blog/FaviconUpload";
import { FederationSharing } from "@/components/dashboard/blog/FederationSharing";
import { FillImage } from "@/components/FillImage";
import { SensitiveImage } from "@/components/blog/SensitiveImage";
import { ImageEditor } from "@/components/media/ImageEditor";
import { isEditable } from "@/components/media/image-edit-geometry";
import {
  COVER_IMAGE_FORMATS,
  coverFrameClass,
  coverObjectPosition,
  normalizeCoverFocusY,
  normalizeCoverFormat,
  type CoverImageFormat,
} from "@/lib/cover-image";
import { usePrimaryBlogSlug } from "@/lib/primary-blog-client";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { formatDate } from "@/lib/format";
import { COMMON_LANGUAGES, languageName } from "@/lib/languages";
import { blogAddress, isPrimaryBlog, siteHost, siteUrl, subdomainsEnabled } from "@/lib/site";
import { useExperimentalFeatures } from "@/lib/experimental";
import { effectiveDisplayMode } from "@/lib/space-mode";
import type {
  Blog,
  BlogMember,
  BlogVisibility,
  Category,
  CommentsMode,
  MediaEditPayload,
  MediaFile,
  SpaceDisplayMode,
} from "@/lib/types";

import { errorMessage } from "./shared";

const SECTIONS = ["identity", "visibility", "display", "languages", "features", "domain", "danger"] as const;
const VISIBILITIES: BlogVisibility[] = ["public", "members", "private"];
const DISPLAY_MODES: SpaceDisplayMode[] = ["wiki", "docs"];
const COMMENT_MODES: CommentsMode[] = ["members", "everyone", "closed"];

/** Settings tab (mockup 5c). It covers identity, visibility, languages, features,
 * domain (disabled until subdomain routing is available) and the danger zone. The danger zone
 * has transfer to a co-author, pause, ZIP export, deletion with a 30-day grace period, and restore. */
export function SettingsTab({ blog, canEdit, onUpdated }: { blog: Blog; canEdit: boolean; onUpdated: (blog: Blog) => void }) {
  const { user, authFetch } = useAuth();
  const { isSolo } = useSiteFlags();
  const primarySlug = usePrimaryBlogSlug();
  const t = useTranslations("Settings");
  const tc = useTranslations("Common");
  const locale = useLocale();
  const notify = useToast();

  const [title, setTitle] = useState(blog.title);
  const [subtitle, setSubtitle] = useState(blog.subtitle ?? "");
  const [description, setDescription] = useState(blog.description ?? "");
  // "Keep original" for the cover upload only, default off.
  const [coverKeepOriginal, setCoverKeepOriginal] = useState(false);
  const [visibility, setVisibility] = useState<BlogVisibility>(blog.visibility);
  const experimental = useExperimentalFeatures();
  const [displayMode, setDisplayMode] = useState<SpaceDisplayMode>(effectiveDisplayMode(blog));
  const [commentsMode, setCommentsMode] = useState<CommentsMode>(blog.comments_mode);
  const [mentionsEnabled, setMentionsEnabled] = useState(blog.mentions_enabled);
  // blog only: integrated wiki (experimental, like wiki and docs Spaces)
  const [wikiEnabled, setWikiEnabled] = useState(blog.wiki_enabled);
  const canToggleWiki = blog.kind === "blog" && (blog.wiki_enabled || experimental.includes("wiki"));
  const [staticPagesEnabled, setStaticPagesEnabled] = useState(blog.static_pages_enabled);
  const [publicMapEnabled, setPublicMapEnabled] = useState(blog.public_map_enabled);
  const [publicHistoryEnabled, setPublicHistoryEnabled] = useState(blog.public_history_enabled ?? false);
  const [publicBibliographyEnabled, setPublicBibliographyEnabled] = useState(blog.public_bibliography_enabled);
  const [publicMediaEnabled, setPublicMediaEnabled] = useState(blog.public_media_enabled);
  const [publicLinksEnabled, setPublicLinksEnabled] = useState(blog.public_links_enabled);
  const [searchIndexingEnabled, setSearchIndexingEnabled] = useState(blog.search_indexing_enabled);
  const [aiCrawlingEnabled, setAiCrawlingEnabled] = useState(blog.ai_crawling_enabled);
  const [defaultAuthorName, setDefaultAuthorName] = useState(blog.default_author_display_name ?? "");
  const [extraLocales, setExtraLocales] = useState<string[]>(blog.extra_locales ?? []);
  const [defaultLocale, setDefaultLocale] = useState(blog.default_locale);
  const [profileLanguages, setProfileLanguages] = useState<string[]>([]);
  const [coverFormat, setCoverFormat] = useState<CoverImageFormat>(normalizeCoverFormat(blog.cover_image_format));
  const [coverFocusY, setCoverFocusY] = useState(normalizeCoverFocusY(blog.cover_image_focus_y));
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const tBlogPage = useTranslations("BlogPage");
  // Library row of the current cover, needed by the image editor.
  const [coverMedia, setCoverMedia] = useState<MediaFile | null>(null);
  const [editingCover, setEditingCover] = useState(false);
  const editableCover = coverMedia && coverMedia.url === blog.cover_image_url && isEditable(coverMedia) ? coverMedia : null;

  const [members, setMembers] = useState<BlogMember[]>([]);
  const [transferTo, setTransferTo] = useState("");
  const [showTransfer, setShowTransfer] = useState(false);
  const [showDelete, setShowDelete] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    if (!user) return;
    api.users
      .profile(user.username)
      .then((p) => setProfileLanguages([p.native_language, ...p.fallback_languages].filter((l): l is string => !!l)))
      .catch(() => undefined);
    if (canEdit) {
      authFetch((token) => api.blogs.members(token, blog.slug))
        .then(setMembers)
        .catch(() => undefined);
    }
  }, [user, canEdit, authFetch, blog.slug]);

  useEffect(() => {
    const url = blog.cover_image_url;
    if (!canEdit || !url) return;
    let active = true;
    async function findCover() {
      const library = await authFetch((token) => api.blogs.mediaLibrary(token, blog.slug));
      if (active) setCoverMedia(library.items.find((m) => m.url === url) ?? null);
    }
    // Without the library the editor is not offered; the other cover settings still work.
    findCover().catch(() => undefined);
    return () => {
      active = false;
    };
  }, [canEdit, authFetch, blog.slug, blog.cover_image_url]);

  /** Saves an edited copy as the cover, then reloads the blog. */
  async function saveCoverEdit(mediaId: string, payload: MediaEditPayload) {
    await authFetch((token) => api.blogs.editMedia(token, blog.slug, mediaId, payload));
    notify(t("coverEdited"));
    // The copy exists now: a failed reload must not keep the editor open, or a retry makes a second copy.
    try {
      const updated = await authFetch((token) => api.blogs.get(blog.slug, token));
      setCoverFocusY(normalizeCoverFocusY(updated.cover_image_focus_y));
      onUpdated(updated);
    } catch (err) {
      setError(errorMessage(err));
    }
  }

  const run = useCallback(
    async (key: string, fn: () => Promise<Blog | void>, done?: string) => {
      setBusy(key);
      setError(null);
      try {
        const updated = await fn();
        if (updated) onUpdated(updated);
        if (done) notify(done);
      } catch (err) {
        setError(errorMessage(err));
      } finally {
        setBusy(null);
      }
    },
    [notify, onUpdated]
  );

  /** Sends only the keys passed in (format and/or focus). The rest of the cover does not change. */
  function saveCoverLayout(layout: { format?: CoverImageFormat; focus_y?: number }) {
    setError(null);
    authFetch((tk) => api.blogs.updateCoverImageLayout(tk, blog.slug, layout))
      .then(onUpdated)
      .catch((err) => setError(errorMessage(err)));
  }

  function chooseCoverFormat(format: CoverImageFormat) {
    if (!canEdit || format === coverFormat) return;
    setCoverFormat(format);
    saveCoverLayout({ format });
  }

  /** The focus point is saved when the pointer or keys are released, not at every slider step. */
  function commitCoverFocus() {
    if (!canEdit || coverFocusY === normalizeCoverFocusY(blog.cover_image_focus_y)) return;
    saveCoverLayout({ focus_y: coverFocusY });
  }

  async function handleSave() {
    setSaving(true);
    setError(null);
    try {
      const updated = await authFetch((token) =>
        api.blogs.update(token, blog.slug, {
          title,
          subtitle,
          description,
          visibility,
          ...(blog.kind !== "blog" ? { display_mode: displayMode } : {}),
          // sent only when changed: switching off is refused (409) while the blog has wiki pages
          ...(blog.kind === "blog" && wikiEnabled !== blog.wiki_enabled ? { wiki_enabled: wikiEnabled } : {}),
          comments_mode: commentsMode,
          mentions_enabled: mentionsEnabled,
          static_pages_enabled: staticPagesEnabled,
          public_map_enabled: publicMapEnabled,
          ...(blog.wiki_enabled ? { public_history_enabled: publicHistoryEnabled } : {}),
          public_bibliography_enabled: publicBibliographyEnabled,
          public_media_enabled: publicMediaEnabled,
          public_links_enabled: publicLinksEnabled,
          search_indexing_enabled: searchIndexingEnabled,
          ai_crawling_enabled: aiCrawlingEnabled,
          default_author_display_name: defaultAuthorName,
          extra_locales: extraLocales,
          default_locale: defaultLocale,
        })
      );
      onUpdated(updated);
      notify(t("savedToast"));
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleExport() {
    setBusy("export");
    try {
      const blob = await authFetch(async (token) => {
        const res = await fetch(api.blogs.exportUrl(blog.slug), { headers: { Authorization: `Bearer ${token}` } });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return res.blob();
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `notturni-${blog.slug}.zip`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(null);
    }
  }

  const coauthors = members.filter((m) => m.role === "co_autore");
  const addableLanguages = profileLanguages.filter((l) => l !== defaultLocale && !extraLocales.includes(l));
  // Current primary language first, so a value outside COMMON_LANGUAGES still shows.
  const primaryLanguageOptions = [defaultLocale, ...COMMON_LANGUAGES.filter((l) => l !== defaultLocale)];
  const fieldCls = "w-full rounded-lg border border-border bg-surface px-3 py-2.5 text-sm text-foreground focus:outline-none focus:border-primary focus:ring-[3px] focus:ring-primary/20 disabled:opacity-60";

  return (
    <div className="grid gap-8 lg:grid-cols-[170px_minmax(0,1fr)]">
      <nav className="hidden flex-col gap-0.5 text-sm text-muted lg:sticky lg:top-6 lg:flex lg:h-fit">
        {SECTIONS.filter((id) => (id !== "display" || blog.kind !== "blog") && !(id === "domain" && isSolo)).map((id) => (
          <a key={id} href={`#settings-${id}`} className={`rounded-md px-2.5 py-1.5 no-underline hover:text-foreground ${id === "danger" ? "text-danger" : ""}`}>
            {t(`sections.${id}`)}
          </a>
        ))}
      </nav>

      <div className="flex flex-col gap-10">
        {blog.deleted_at && (
          <Alert kind="error">
            {t("deletedNotice", { date: formatDate(blog.deleted_at, locale) })}{" "}
            <button type="button" className="font-semibold underline" onClick={() => run("restore", () => authFetch((tk) => api.blogs.restore(tk, blog.slug)), t("restoredToast"))}>
              {t("danger.restoreAction")}
            </button>
          </Alert>
        )}
        {blog.is_paused && !blog.deleted_at && <Alert kind="info">{t("pausedNotice")}</Alert>}
        {error && <Alert kind="error">{error}</Alert>}

        <section id="settings-identity" className="flex scroll-mt-6 flex-col gap-4">
          <CardTitle>{t("sections.identity")}</CardTitle>
          <div className="grid gap-4 sm:grid-cols-2">
            <FieldGroup className="mb-0">
              <Label htmlFor="blog-title">{t("title")}</Label>
              <Input id="blog-title" value={title} onChange={(e) => setTitle(e.target.value)} disabled={!canEdit} />
            </FieldGroup>
            <FieldGroup className="mb-0">
              <Label htmlFor="blog-slug">{t("slug")}</Label>
              <span id="blog-slug" aria-describedby="blog-slug-help" className="flex items-center gap-1 rounded-lg border border-border bg-surface px-3 py-2.5 font-mono text-[13px] text-muted">
                {isPrimaryBlog(blog.slug, primarySlug) ? (
                  <span className="text-foreground">{subdomainsEnabled() ? siteHost() : siteUrl()}</span>
                ) : subdomainsEnabled() ? (
                  <>
                    <span className="text-foreground">{blog.slug}</span>.{siteHost()}
                  </>
                ) : (
                  <>
                    {siteUrl()}/<span className="text-foreground">{blog.slug}</span>
                  </>
                )}
              </span>
              <FieldHelp id="blog-slug-help">{t("slugHint")}</FieldHelp>
            </FieldGroup>
            <FieldGroup className="mb-0">
              <Label htmlFor="blog-subtitle" hint={`${subtitle.length} / 64`}>
                {t("subtitle")}
              </Label>
              <Input id="blog-subtitle" maxLength={64} value={subtitle} onChange={(e) => setSubtitle(e.target.value)} disabled={!canEdit} />
            </FieldGroup>
            <FieldGroup className="mb-0">
              <Label htmlFor="blog-pen-name">{t("defaultAuthor")}</Label>
              <Input id="blog-pen-name" placeholder={t("defaultAuthorPlaceholder")} value={defaultAuthorName} onChange={(e) => setDefaultAuthorName(e.target.value)} disabled={!canEdit} />
            </FieldGroup>
          </div>
          <FieldGroup className="mb-0">
            <Label htmlFor="blog-description" hint={`${description.length} / 256`}>
              {t("description")}
            </Label>
            <TextArea id="blog-description" maxLength={256} rows={3} value={description} onChange={(e) => setDescription(e.target.value)} disabled={!canEdit} />
          </FieldGroup>
          <div className="grid gap-4 sm:grid-cols-2">
            <FieldGroup className="mb-0">
              <Label htmlFor="blog-cover">{t("coverImage")}</Label>
              <label className="mb-2 flex min-h-11 items-start gap-2 text-sm text-foreground">
                <input
                  type="checkbox"
                  className="mt-1"
                  checked={coverKeepOriginal}
                  onChange={(e) => setCoverKeepOriginal(e.target.checked)}
                  disabled={!canEdit}
                  aria-describedby="blog-cover-keep-original-help"
                />
                <span>
                  {t("coverKeepOriginal")}
                  <span id="blog-cover-keep-original-help" className="block text-xs text-muted">
                    {t("coverKeepOriginalHelp")} {t("uploadLimit")}
                  </span>
                </span>
              </label>
              <div id="blog-cover" aria-describedby="blog-cover-help" className="max-w-xs">
                <CoverImageUpload
                  value={blog.cover_image_url}
                  isSensitive={blog.cover_image_is_sensitive}
                  categories={blog.cover_image_categories}
                  altText={blog.cover_image_alt_text}
                  onAltTextChange={(altText) => {
                    void authFetch((tk) =>
                      api.blogs.updateCoverImageCategories(tk, blog.slug, blog.cover_image_categories, altText)
                    ).then(onUpdated);
                  }}
                  onChange={(url, sensitive, categories) => {
                    if (url === null) {
                      void authFetch((tk) => api.blogs.deleteCoverImage(tk, blog.slug)).then(onUpdated);
                    } else if (url === blog.cover_image_url) {
                      void authFetch((tk) => api.blogs.updateCoverImageCategories(tk, blog.slug, categories)).then(onUpdated);
                    }
                  }}
                  onUpload={(file) =>
                    authFetch((tk) => api.blogs.uploadCoverImage(tk, blog.slug, file, { keepOriginal: coverKeepOriginal })).then((updated) => {
                      onUpdated(updated);
                      return { url: updated.cover_image_url ?? "", is_sensitive: updated.cover_image_is_sensitive };
                    })
                  }
                />
              </div>
              <FieldHelp id="blog-cover-help">{t("coverImageHint")}</FieldHelp>
              {canEdit && editableCover && (
                <Button type="button" size="sm" variant="secondary" className="min-h-11 self-start" onClick={() => setEditingCover(true)}>
                  {t("coverEdit")}
                </Button>
              )}
              {editingCover && editableCover && (
                <ImageEditor
                  src={editableCover.url}
                  alt={blog.cover_image_alt_text || editableCover.alt_text}
                  useAsCover
                  onSave={(payload) => saveCoverEdit(editableCover.id, payload)}
                  onClose={() => setEditingCover(false)}
                />
              )}
            </FieldGroup>
            <FieldGroup className="mb-0">
              <Label htmlFor="blog-favicon">{t("favicon")}</Label>
              <FaviconUpload
                value={blog.favicon_url}
                onUpload={(file, keepMetadata) =>
                  authFetch((tk) => api.blogs.uploadFavicon(tk, blog.slug, file, keepMetadata)).then((updated) => {
                    onUpdated(updated);
                    return updated.favicon_url;
                  })
                }
                onRemove={() => authFetch((tk) => api.blogs.deleteFavicon(tk, blog.slug)).then(onUpdated)}
              />
              <FieldHelp id="blog-favicon-help">{t("faviconHint")}</FieldHelp>
            </FieldGroup>
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="flex flex-col gap-4">
              <FieldGroup className="mb-0">
                <span id="blog-cover-format-label" className="text-sm font-medium text-foreground">
                  {t("coverFormat")}
                </span>
                <SegmentedControl
                  value={coverFormat}
                  onChange={chooseCoverFormat}
                  options={COVER_IMAGE_FORMATS.map((f) => ({ value: f, label: t(`coverFormat${f[0].toUpperCase()}${f.slice(1)}`) }))}
                />
              </FieldGroup>
              <FieldGroup className="mb-0">
                <Label htmlFor="blog-cover-focus">{t("coverFocus")}</Label>
                <input
                  id="blog-cover-focus"
                  type="range"
                  min={0}
                  max={100}
                  step={1}
                  value={coverFocusY}
                  disabled={!canEdit}
                  aria-describedby="blog-cover-focus-help"
                  onChange={(e) => setCoverFocusY(normalizeCoverFocusY(Number(e.target.value)))}
                  onPointerUp={commitCoverFocus}
                  onKeyUp={commitCoverFocus}
                  className="w-full accent-primary"
                />
                <FieldHelp id="blog-cover-focus-help">{t("coverFocusHint")}</FieldHelp>
              </FieldGroup>
            </div>
            <FieldGroup className="mb-0">
              <span className="text-sm font-medium text-foreground">{t("coverPreview")}</span>
              <div className={`relative w-full overflow-hidden rounded-xl border border-border bg-surface ${coverFrameClass(coverFormat)}`}>
                {blog.cover_image_url ? (
                  blog.cover_image_is_sensitive ? (
                    <SensitiveImage
                      src={blog.cover_image_url}
                      sensitive
                      className="block h-full w-full"
                      objectPosition={coverObjectPosition(coverFocusY)}
                      revealLabel={tBlogPage("revealCover")}
                      sensitiveLabel={tBlogPage("sensitiveCover")}
                      expandLabel={tBlogPage("expandImage")}
                      sizes="(min-width: 640px) 480px, 100vw"
                    />
                  ) : (
                    <FillImage
                      src={blog.cover_image_url}
                      alt=""
                      sizes="(min-width: 640px) 480px, 100vw"
                      className="object-cover"
                      style={{ objectPosition: coverObjectPosition(coverFocusY) }}
                    />
                  )
                ) : (
                  <span className="absolute inset-0 flex items-center justify-center p-4 text-center text-[13px] text-muted">
                    {t("coverPreviewEmpty")}
                  </span>
                )}
              </div>
            </FieldGroup>
          </div>
        </section>

        <section id="settings-visibility" className="flex scroll-mt-6 flex-col gap-4">
          <CardTitle>{t("sections.visibility")}</CardTitle>
          <div className="grid gap-2.5 sm:grid-cols-3">
            {VISIBILITIES.map((v) => (
              <button
                key={v}
                type="button"
                disabled={!canEdit}
                onClick={() => setVisibility(v)}
                className={`flex flex-col gap-0.5 rounded-lg border px-3.5 py-3 text-left transition ${visibility === v ? "border-primary bg-primary/5" : "border-border hover:border-primary/40"}`}
              >
                <span className="text-sm font-semibold text-foreground">{t(`vis.${v}`)}</span>
                <span className="text-[13px] text-muted">{t(`vis.${v}Sub`)}</span>
              </button>
            ))}
          </div>
          <div className="flex flex-col gap-3 rounded-xl border border-border bg-surface px-4 py-3">
            <Toggle checked={searchIndexingEnabled} onChange={(v) => canEdit && setSearchIndexingEnabled(v)} label={t("indexing")} />
            <span className="-mt-2 text-[13px] text-muted">{t("indexingSub")}</span>
            <Toggle checked={aiCrawlingEnabled} onChange={(v) => canEdit && setAiCrawlingEnabled(v)} label={t("aiCrawling")} />
            <span className="-mt-2 text-[13px] text-muted">{t("aiCrawlingSub")}</span>
          </div>
        </section>

        {blog.kind !== "blog" && (
          <section id="settings-display" className="flex scroll-mt-6 flex-col gap-4">
            <CardTitle>{t("sections.display")}</CardTitle>
            <div className="grid gap-2.5 sm:grid-cols-2">
              {DISPLAY_MODES.filter((m) => m === displayMode || experimental.includes(m)).map((m) => (
                <button
                  key={m}
                  type="button"
                  disabled={!canEdit}
                  onClick={() => setDisplayMode(m)}
                  aria-pressed={displayMode === m}
                  className={`flex flex-col gap-0.5 rounded-lg border px-3.5 py-3 text-left transition ${displayMode === m ? "border-primary bg-primary/5" : "border-border hover:border-primary/40"}`}
                >
                  <span className="text-sm font-semibold text-foreground">{t(`display.${m}`)}</span>
                  <span className="text-[13px] text-muted">{t(`display.${m}Sub`)}</span>
                </button>
              ))}
            </div>
          </section>
        )}

        <section id="settings-languages" className="flex scroll-mt-6 flex-col gap-4">
          <CardTitle>{t("sections.languages")}</CardTitle>
          {canEdit && (
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="blog-primary-language">{t("primaryLanguage")}</Label>
              <select
                id="blog-primary-language"
                value={defaultLocale}
                onChange={(e) => {
                  const next = e.target.value;
                  // The new primary language cannot also be a secondary one.
                  setDefaultLocale(next);
                  setExtraLocales((prev) => prev.filter((c) => c !== next));
                }}
                className={fieldCls}
              >
                {primaryLanguageOptions.map((code) => (
                  <option key={code} value={code}>
                    {languageName(code, locale)}
                  </option>
                ))}
              </select>
            </div>
          )}
          <div className="flex flex-wrap items-center gap-2">
            <span className="rounded-full bg-primary/10 px-3 py-1 text-[13px] text-primary">{t("primary", { lang: languageName(defaultLocale, locale) })}</span>
            {extraLocales.map((code) => (
              <span key={code} className="flex items-center gap-1.5 rounded-full border border-border px-3 py-1 text-[13px]">
                {languageName(code, locale)}
                {canEdit && (
                  <button type="button" onClick={() => setExtraLocales((prev) => prev.filter((c) => c !== code))} className="text-muted hover:text-foreground" aria-label={tc("remove")}>
                    ×
                  </button>
                )}
              </span>
            ))}
            {canEdit && addableLanguages.length > 0 && (
              <select
                value=""
                onChange={(e) => e.target.value && setExtraLocales((prev) => [...prev, e.target.value])}
                className="rounded-full border border-dashed border-border bg-transparent px-3 py-1 text-[13px] text-muted"
              >
                <option value="">{t("addLanguage")}</option>
                {addableLanguages.map((code) => (
                  <option key={code} value={code}>
                    {languageName(code, locale)}
                  </option>
                ))}
              </select>
            )}
          </div>
          <span className="text-[13px] text-muted">{t("languagesNote")}</span>
        </section>

        <section id="settings-features" className="flex scroll-mt-6 flex-col gap-4">
          <CardTitle>{t("sections.features")}</CardTitle>
          <div className="flex flex-col gap-3 rounded-xl border border-border bg-surface px-4 py-3">
            {canToggleWiki && (
              <>
                <Toggle checked={wikiEnabled} onChange={(v) => canEdit && setWikiEnabled(v)} label={t("features.wiki")} />
                <span className="-mt-2 text-[13px] text-muted">{t("features.wikiSub")}</span>
              </>
            )}
            <Toggle checked={mentionsEnabled} onChange={(v) => canEdit && setMentionsEnabled(v)} label={t("features.mentions")} />
            <span className="-mt-2 text-[13px] text-muted">{t("features.mentionsSub")}</span>
            <Toggle checked={staticPagesEnabled} onChange={(v) => canEdit && setStaticPagesEnabled(v)} label={t("features.pages")} />
            <span className="-mt-2 text-[13px] text-muted">{t("features.pagesSub")}</span>
            <Toggle checked={publicMapEnabled} onChange={(v) => canEdit && setPublicMapEnabled(v)} label={t("features.publicMap")} />
            <span className="-mt-2 text-[13px] text-muted">{t("features.publicMapSub")}</span>
            {blog.wiki_enabled && (
              <>
                <Toggle checked={publicHistoryEnabled} onChange={(v) => canEdit && setPublicHistoryEnabled(v)} label={t("features.publicHistory")} />
                <span className="-mt-2 text-[13px] text-muted">{t("features.publicHistorySub")}</span>
              </>
            )}
            <Toggle checked={publicBibliographyEnabled} onChange={(v) => canEdit && setPublicBibliographyEnabled(v)} label={t("features.bibliography")} />
            <span className="-mt-2 text-[13px] text-muted">{t("features.bibliographySub")}</span>
            <Toggle checked={publicMediaEnabled} onChange={(v) => canEdit && setPublicMediaEnabled(v)} label={t("features.media")} />
            <span className="-mt-2 text-[13px] text-muted">{t("features.mediaSub")}</span>
            <Toggle checked={publicLinksEnabled} onChange={(v) => canEdit && setPublicLinksEnabled(v)} label={t("features.links")} />
            <span className="-mt-2 text-[13px] text-muted">{t("features.linksSub")}</span>
          </div>
          <div className="flex flex-col gap-2">
            <SectionLabel>{t("commentsPolicy")}</SectionLabel>
            <div className="grid gap-2.5 sm:grid-cols-3">
              {COMMENT_MODES.map((m) => (
                <button
                  key={m}
                  type="button"
                  disabled={!canEdit}
                  onClick={() => setCommentsMode(m)}
                  className={`flex flex-col gap-0.5 rounded-lg border px-3.5 py-3 text-left transition ${commentsMode === m ? "border-primary bg-primary/5" : "border-border hover:border-primary/40"}`}
                >
                  <span className="text-sm font-semibold text-foreground">{t(`comments.${m}`)}</span>
                  <span className="text-[13px] text-muted">{t(`comments.${m}Sub`)}</span>
                </button>
              ))}
            </div>
          </div>
        </section>

        {/* Custom domain is platform-only: the box is hidden in solo (API unchanged). */}
        {!isSolo && (
          <section id="settings-domain" className="flex scroll-mt-6 flex-col gap-3 opacity-70">
            <CardTitle>{t("sections.domain")}</CardTitle>
            <FieldGroup className="mb-0 max-w-md">
              <Label htmlFor="blog-domain">{t("customDomain")}</Label>
              <Input id="blog-domain" disabled value={blog.custom_domain ?? ""} placeholder={`${blog.slug}.example.eu`} />
            </FieldGroup>
            <span className="text-[13px] text-muted">{t("domainNote", { host: isPrimaryBlog(blog.slug, primarySlug) ? (subdomainsEnabled() ? siteHost() : siteUrl()) : blogAddress(blog.slug) })}</span>
          </section>
        )}

        {canEdit && (
          <div className="sticky bottom-4 flex justify-end lg:static">
            <Button onClick={handleSave} disabled={saving}>
              {saving ? tc("saving") : t("save")}
            </Button>
          </div>
        )}

        {/* The key reloads the state after a change that can affect it. */}
        {canEdit && (
          <FederationSharing
            key={[blog.slug, blog.visibility, blog.search_indexing_enabled, blog.display_mode, blog.is_paused, blog.deleted_at].join("|")}
            blogSlug={blog.slug}
          />
        )}

        <CategoriesSettings blogSlug={blog.slug} canEdit={canEdit} />

        {canEdit && (
          <section id="settings-danger" className="flex scroll-mt-6 flex-col gap-3">
            <CardTitle>
              <span className="text-danger">{t("dangerZone")}</span>
            </CardTitle>
            <div className="overflow-hidden rounded-xl border border-danger/40">
              <DangerRow title={t("danger.transfer")} sub={t("danger.transferSub")}>
                {!showTransfer ? (
                  <Button size="sm" variant="secondary" disabled={coauthors.length === 0} onClick={() => setShowTransfer(true)}>
                    {t("danger.transferAction")}
                  </Button>
                ) : (
                  <form
                    className="flex items-center gap-2"
                    onSubmit={(e: FormEvent) => {
                      e.preventDefault();
                      void run("transfer", () => authFetch((tk) => api.blogs.transfer(tk, blog.slug, transferTo)), t("transferredToast")).then(() => setShowTransfer(false));
                    }}
                  >
                    <select value={transferTo} onChange={(e) => setTransferTo(e.target.value)} required className={fieldCls}>
                      <option value="">—</option>
                      {coauthors.map((m) => (
                        <option key={m.user_id} value={m.username}>
                          @{m.username}
                        </option>
                      ))}
                    </select>
                    <Button size="sm" variant="danger" type="submit" disabled={!transferTo || busy === "transfer"}>
                      {tc("confirm")}
                    </Button>
                    <Button size="sm" variant="ghost" type="button" onClick={() => setShowTransfer(false)}>
                      {tc("cancel")}
                    </Button>
                  </form>
                )}
              </DangerRow>
              <DangerRow title={blog.is_paused ? t("danger.resume") : t("danger.pause")} sub={t("danger.pauseSub")}>
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={busy === "pause"}
                  onClick={() => run("pause", () => authFetch((tk) => api.blogs.update(tk, blog.slug, { is_paused: !blog.is_paused })), blog.is_paused ? t("resumedToast") : t("pausedToast"))}
                >
                  {blog.is_paused ? t("danger.resumeAction") : t("danger.pauseAction")}
                </Button>
              </DangerRow>
              <DangerRow title={t("danger.export")} sub={t("danger.exportSub")}>
                <Button size="sm" variant="secondary" disabled={busy === "export"} onClick={handleExport}>
                  {busy === "export" ? tc("loading") : t("danger.exportAction")}
                </Button>
              </DangerRow>
              <DangerRow title={t("danger.delete")} sub={t("danger.deleteSub")}>
                {blog.is_primary && !blog.deleted_at ? (
                  <span className="max-w-xs text-right text-[13px] text-muted">{t("danger.primaryDeleteNote")}</span>
                ) : blog.deleted_at ? (
                  <Button size="sm" variant="secondary" disabled={busy === "restore"} onClick={() => run("restore", () => authFetch((tk) => api.blogs.restore(tk, blog.slug)), t("restoredToast"))}>
                    {t("danger.restoreAction")}
                  </Button>
                ) : (
                  <Button size="sm" variant="danger" onClick={() => setShowDelete(true)}>
                    {t("danger.deleteAction")}
                  </Button>
                )}
              </DangerRow>
            </div>
            <ConfirmDialog
              open={showDelete}
              title={t("confirmTitle", { title: blog.title })}
              body={t("confirmBody")}
              confirmText={blog.slug}
              confirmLabel={t("confirmLabel")}
              onCancel={() => setShowDelete(false)}
              onConfirm={() => {
                setShowDelete(false);
                void run("delete", () => authFetch((tk) => api.blogs.softDelete(tk, blog.slug, blog.slug)), t("deletedToast"));
              }}
            />
          </section>
        )}
      </div>
    </div>
  );
}

function DangerRow({ title, sub, children }: { title: string; sub: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-3 border-b border-danger/20 px-4 py-4 last:border-0 sm:flex-row sm:items-center sm:justify-between">
      <div className="flex flex-col gap-0.5">
        <span className="text-sm font-medium text-foreground">{title}</span>
        <span className="text-[13px] text-muted">{sub}</span>
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

function CategoriesSettings({ blogSlug, canEdit }: { blogSlug: string; canEdit: boolean }) {
  const { authFetch } = useAuth();
  const t = useTranslations("Settings");
  const tc = useTranslations("Common");
  const [categories, setCategories] = useState<Category[] | null>(null);
  const [name, setName] = useState("");
  const [slug, setSlug] = useState("");
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    api.blogs.listCategories(blogSlug).then(setCategories).catch(() => undefined);
  }, [blogSlug]);

  useEffect(load, [load]);

  async function handleAdd(event: FormEvent) {
    event.preventDefault();
    setError(null);
    try {
      await authFetch((token) => api.blogs.createCategory(token, blogSlug, { name, slug }));
      setName("");
      setSlug("");
      load();
    } catch (err) {
      setError(errorMessage(err));
    }
  }

  async function handleDelete(categoryId: string) {
    try {
      await authFetch((token) => api.blogs.deleteCategory(token, blogSlug, categoryId));
      load();
    } catch (err) {
      setError(errorMessage(err));
    }
  }

  return (
    <Card className="flex flex-col gap-3">
      <CardTitle>{t("categories")}</CardTitle>
      <p className="text-[13px] text-muted">{t("categoriesSub")}</p>
      <ul className="flex flex-wrap gap-2">
        {categories?.map((c) => (
          <li key={c.id} className="flex items-center gap-1.5 rounded-full border border-border px-3 py-1 text-[13px]">
            {c.name}
            {canEdit && (
              <button type="button" onClick={() => handleDelete(c.id)} className="text-muted hover:text-foreground" aria-label={tc("remove")}>
                ×
              </button>
            )}
          </li>
        ))}
        {categories?.length === 0 && <li className="text-[13px] text-muted">{t("noCategories")}</li>}
      </ul>
      {canEdit && (
        <form onSubmit={handleAdd} className="flex flex-wrap items-end gap-3">
          <div>
            <Label htmlFor="cat-name">{t("categoryName")}</Label>
            <Input id="cat-name" required value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="cat-slug">{t("categorySlug")}</Label>
            <Input id="cat-slug" required value={slug} onChange={(e) => setSlug(e.target.value)} />
          </div>
          <Button type="submit" size="sm">
            {tc("add")}
          </Button>
        </form>
      )}
      {error && <Alert kind="error">{error}</Alert>}
    </Card>
  );
}
