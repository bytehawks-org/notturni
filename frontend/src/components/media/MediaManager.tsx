"use client";

import { useLocale, useTranslations } from "next-intl";
import Link from "next/link";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { ArchiveControls, ArchivePager, useArchiveView } from "@/components/archive/ArchiveControls";
import { useSiteFlags } from "@/components/SiteConfigProvider";
import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { FilterChip } from "@/components/ui/Pill";
import { EmptyState, SkeletonCards } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError, type UploadOptions } from "@/lib/api";
import { ARCHIVE_IMAGE_PAGE_SIZE, filterArchive, listArchiveYears, paginateArchive } from "@/lib/archive";
import { SENSITIVITY_CATEGORIES, isMediaSensitive, type SensitivityCategory } from "@/lib/content-media";
import { formatDate } from "@/lib/format";
import type { MediaBulkDeleteResult, MediaEditPayload } from "@/lib/types";

import { ImageEditor } from "./ImageEditor";
import { isEditable } from "./image-edit-geometry";
import {
  type ManagerMedia,
  type MediaFilter,
  type MediaSort,
  applyMediaQuery,
  fileNameOf,
  groupIdsByBlog,
  isLocked,
  markdownOf,
  mediaDate,
  sameTags,
  selectableIds,
  usageLabelKey,
} from "./media-view";
import { TagsEditor } from "./TagsEditor";

/** Blog the viewer sees in the manager. `writable` decides whether the viewer can change its media. */
export interface ManagerBlog {
  slug: string;
  title: string;
  writable: boolean;
}

/** Editable metadata, sent to PATCH /blogs/{slug}/media/{id}. */
export interface MediaMetadata {
  alt_text: string;
  title: string;
  caption: string;
  categories: SensitivityCategory[];
  /** Sent only when the user changed the own tags, so an omitted key leaves them untouched. */
  tags?: string[];
}

export interface MediaManagerProps {
  /** `blog`: one blog, the Media tab. `all`: every blog of the user, with a blog filter. */
  scope: "blog" | "all";
  /** null while loading. */
  items: ManagerMedia[] | null;
  error: string | null;
  blogs: ManagerBlog[];
  onSave: (media: ManagerMedia, payload: MediaMetadata) => Promise<unknown>;
  onDelete: (media: ManagerMedia) => Promise<unknown>;
  onBulkDelete: (blogSlug: string, ids: string[]) => Promise<MediaBulkDeleteResult>;
  /** `options.keepOriginal` comes from the "keep original" checkbox (default off). */
  onUpload: (file: File, blogSlug: string, options: UploadOptions) => Promise<unknown>;
  /** Optional: saves an edited copy. The image editor is offered only when provided. */
  onEdit?: (media: ManagerMedia, payload: MediaEditPayload) => Promise<unknown>;
  /** Optional: imports the images cited in posts. Shown only when provided. */
  onSync?: () => Promise<unknown>;
}

/** The API accepts at most 100 ids per bulk delete request. */
const BULK_DELETE_MAX = 100;

function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function errorText(err: unknown, fallback: string): string {
  return err instanceof ApiClientError ? err.message : fallback;
}

/** Media library manager shared by the blog Media tab and the user-wide media page. */
export function MediaManager(props: MediaManagerProps) {
  const { scope, items, error, blogs, onSave, onDelete, onBulkDelete, onUpload, onEdit, onSync } = props;
  const t = useTranslations("MediaManager");
  const tc = useTranslations("Common");
  const locale = useLocale();
  const notify = useToast();
  const { isSolo } = useSiteFlags();
  const fileInput = useRef<HTMLInputElement>(null);

  const [checked, setChecked] = useState<Set<string>>(() => new Set());
  // Any change of search, period, filter, blog, sort or page clears the selection,
  // so a bulk delete can only reach files the user still sees on the page.
  const clearChecked = useCallback(() => setChecked(new Set()), []);
  const view = useArchiveView(clearChecked);
  const [filter, setFilter] = useState<MediaFilter>("all");
  const [blogFilter, setBlogFilter] = useState<string>("");
  const [sort, setSort] = useState<MediaSort>("date-desc");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [confirmBulk, setConfirmBulk] = useState(false);
  const [bulkReport, setBulkReport] = useState<{ deleted: number; blocked: string[] } | null>(null);
  const [uploadBlog, setUploadBlog] = useState<string>("");
  const [keepOriginal, setKeepOriginal] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [editing, setEditing] = useState(false);

  const writable = useMemo(() => new Set(blogs.filter((b) => b.writable).map((b) => b.slug)), [blogs]);
  const canUpload = writable.size > 0;
  const uploadTarget = uploadBlog && writable.has(uploadBlog) ? uploadBlog : (blogs.find((b) => b.writable)?.slug ?? "");

  const all = items ?? [];
  // Chip, blog and sort filters, then text and period, then the page. Totals above stay global.
  const matched = filterArchive(
    applyMediaQuery(all, {
      search: "",
      filter,
      blogSlug: scope === "all" && blogFilter ? blogFilter : null,
      sort,
    }),
    {
      text: (m) => [m.title, m.alt_text, m.caption, fileNameOf(m.url), ...(m.tags ?? []), ...(m.inherited_tags ?? [])],
      dates: (m) => [mediaDate(m)],
    },
    view,
  );
  const years = listArchiveYears(all, (m) => [mediaDate(m)]);
  const pageData = paginateArchive(matched, view.page, ARCHIVE_IMAGE_PAGE_SIZE);
  const visible = pageData.items;
  const selected = all.find((m) => m.id === selectedId) ?? null;
  // Only unused media in writable blogs on the visible page can be selected or deleted.
  const selectable = new Set(selectableIds(all, writable));
  const visibleSelectable = visible.filter((m) => selectable.has(m.id));
  const effective = new Set([...checked].filter((id) => visibleSelectable.some((m) => m.id === id)));

  // Escape closes the detail panel, from anywhere on the page. The open editor handles its own Escape.
  useEffect(() => {
    if (!selectedId || editing) return;
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") setSelectedId(null);
    }
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [selectedId, editing]);

  /** Runs an action with the busy flag, the error alert and the success toast. */
  async function run(fn: () => Promise<unknown>, done?: string): Promise<boolean> {
    setBusy(true);
    setActionError(null);
    try {
      await fn();
      if (done) notify(done);
      return true;
    } catch (err) {
      setActionError(errorText(err, tc("unexpectedError")));
      return false;
    } finally {
      setBusy(false);
    }
  }

  function toggle(id: string) {
    setChecked((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  async function bulkDelete() {
    const groups = groupIdsByBlog(all, effective);
    const deleted: string[] = [];
    const blocked: string[] = [];
    const nameOf = new Map(all.map((m) => [m.id, fileNameOf(m.url)]));
    setBusy(true);
    setActionError(null);
    try {
      for (const [slug, ids] of groups) {
        for (let i = 0; i < ids.length; i += BULK_DELETE_MAX) {
          const result = await onBulkDelete(slug, ids.slice(i, i + BULK_DELETE_MAX));
          deleted.push(...result.deleted);
          for (const b of result.blocked) blocked.push(`${nameOf.get(b.id) ?? b.id}: ${b.reason === "in_use" ? t("blockedInUse") : t("blockedNotFound")}`);
        }
      }
      setBulkReport({ deleted: deleted.length, blocked });
    } catch (err) {
      setActionError(errorText(err, tc("unexpectedError")));
    } finally {
      setBusy(false);
      setConfirmBulk(false);
      setChecked(new Set());
    }
  }

  const selectedBlog = selected ? blogs.find((b) => b.slug === selected.blog_slug) : undefined;

  return (
    <div className={`grid gap-6 ${selected ? "xl:grid-cols-[minmax(0,1fr)_340px]" : ""}`}>
      <div className="flex min-w-0 flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-col gap-0.5">
            <span className="text-sm text-muted">
              {items ? t("summary", { count: all.length, size: formatBytes(all.reduce((sum, m) => sum + m.size_bytes, 0)) }) : tc("loading")}
            </span>
            <span className="text-[13px] text-muted">{t("storedNote")}</span>
          </div>
          {(canUpload || onSync) && (
            <div className="flex flex-wrap items-center gap-2">
              {onSync && scope === "blog" && canUpload && (
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={busy}
                  onClick={() => void run(() => onSync(), t("synced"))}
                >
                  {t("sync")}
                </Button>
              )}
              {canUpload && scope === "all" && writable.size > 1 && (
                <label className="flex items-center gap-1.5 text-[13px] text-muted">
                  {t("uploadTo")}
                  <select
                    value={uploadTarget}
                    onChange={(e) => setUploadBlog(e.target.value)}
                    className="rounded-lg border border-border bg-background px-2 py-1.5 text-sm text-foreground"
                  >
                    {blogs
                      .filter((b) => b.writable)
                      .map((b) => (
                        <option key={b.slug} value={b.slug}>
                          {b.title}
                        </option>
                      ))}
                  </select>
                </label>
              )}
              {canUpload && (
                <>
                  <label className="flex min-h-11 items-center gap-1.5 text-[13px] text-muted">
                    <input
                      type="checkbox"
                      checked={keepOriginal}
                      onChange={(e) => setKeepOriginal(e.target.checked)}
                      disabled={busy}
                      aria-describedby="media-keep-original-help"
                    />
                    {t("keepOriginal")}
                  </label>
                  <Button size="sm" disabled={busy} onClick={() => fileInput.current?.click()}>
                    {t("upload")}
                  </Button>
                  <p id="media-keep-original-help" className="basis-full text-xs text-muted">
                    {t("keepOriginalHelp")} {t("uploadLimit")}
                  </p>
                  <input
                    ref={fileInput}
                    type="file"
                    accept="image/png,image/jpeg,image/webp,image/gif"
                    className="hidden"
                    aria-label={t("upload")}
                    onChange={(e) => {
                      const f = e.target.files?.[0];
                      if (f && uploadTarget) void run(() => onUpload(f, uploadTarget, { keepOriginal }), t("uploaded"));
                      e.target.value = "";
                    }}
                  />
                </>
              )}
            </div>
          )}
        </div>

        <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-end">
          <ArchiveControls
            idPrefix="media"
            q={view.q}
            year={view.year}
            month={view.month}
            years={years}
            onQChange={view.setQ}
            onYearChange={view.setYear}
            onMonthChange={view.setMonth}
          />
          <div className="flex flex-wrap gap-2">
            <label className="flex flex-col gap-1 text-[13px] text-muted">
              {t("sortLabel")}
              <select
                value={sort}
                onChange={(e) => {
                  setSort(e.target.value as MediaSort);
                  view.setPage(1);
                }}
                className="rounded-lg border border-border bg-background px-2 py-2 text-sm text-foreground"
              >
                <option value="date-desc">{t("sort.date-desc")}</option>
                <option value="date-asc">{t("sort.date-asc")}</option>
                <option value="size-desc">{t("sort.size-desc")}</option>
                <option value="size-asc">{t("sort.size-asc")}</option>
              </select>
            </label>
            {scope === "all" && (
              <label className="flex flex-col gap-1 text-[13px] text-muted">
                {t("blogFilter")}
                <select
                  value={blogFilter}
                  onChange={(e) => {
                    setBlogFilter(e.target.value);
                    view.setPage(1);
                  }}
                  className="rounded-lg border border-border bg-background px-2 py-2 text-sm text-foreground"
                >
                  <option value="">{t("allBlogs")}</option>
                  {blogs.map((b) => (
                    <option key={b.slug} value={b.slug}>
                      {b.title}
                    </option>
                  ))}
                </select>
              </label>
            )}
          </div>
        </div>

        <div role="group" aria-label={t("filterLabel")} className="flex flex-wrap gap-1.5">
          {(["all", "unused", "no-alt", "sensitive"] as MediaFilter[]).map((f) => (
            <FilterChip
              key={f}
              active={filter === f}
              onClick={() => {
                setFilter(f);
                view.setPage(1);
              }}
            >
              {t(`filter.${f}`)}
            </FilterChip>
          ))}
        </div>

        {canUpload && visibleSelectable.length > 0 && (
          <div className="flex flex-wrap items-center gap-2 rounded-lg border border-border bg-surface px-3 py-2 text-[13px]">
            <span className="text-muted">{t("selectedCount", { count: effective.size })}</span>
            <Button size="sm" variant="secondary" disabled={busy} onClick={() => setChecked(new Set(visibleSelectable.map((m) => m.id)))}>
              {t("selectUnused")}
            </Button>
            {effective.size > 0 && (
              <>
                <Button size="sm" variant="ghost" disabled={busy} onClick={() => setChecked(new Set())}>
                  {t("clearSelection")}
                </Button>
                <Button size="sm" variant="danger" disabled={busy} onClick={() => setConfirmBulk(true)}>
                  {t("deleteSelected", { count: effective.size })}
                </Button>
              </>
            )}
          </div>
        )}

        {confirmBulk && (
          <div role="alertdialog" aria-labelledby="media-bulk-title" className="flex flex-wrap items-center gap-3 rounded-lg border border-danger bg-surface p-3 text-sm">
            <span id="media-bulk-title" className="font-medium">
              {t("bulkConfirm", { count: effective.size })}
            </span>
            <Button size="sm" variant="danger" disabled={busy} onClick={() => void bulkDelete()}>
              {tc("confirm")}
            </Button>
            <Button size="sm" variant="ghost" onClick={() => setConfirmBulk(false)}>
              {tc("cancel")}
            </Button>
          </div>
        )}

        {bulkReport && (
          <Alert kind={bulkReport.blocked.length > 0 ? "info" : "success"}>
            <div className="flex flex-col gap-1">
              <span>{t("bulkResult", { deleted: bulkReport.deleted, blocked: bulkReport.blocked.length })}</span>
              {bulkReport.blocked.map((line) => (
                <span key={line} className="text-[13px]">
                  {line}
                </span>
              ))}
            </div>
          </Alert>
        )}
        {error && <Alert kind="error">{error}</Alert>}
        {actionError && <Alert kind="error">{actionError}</Alert>}

        {items === null && !error && <SkeletonCards count={4} />}
        {items !== null && all.length === 0 && <EmptyState glyph="▣" title={t("emptyTitle")} body={t("emptyBody")} />}
        {items !== null && all.length > 0 && visible.length === 0 && <p className="text-sm text-muted">{t("noMatch")}</p>}

        {visible.length > 0 && (
          <ul className="grid grid-cols-2 gap-3 md:gap-5 lg:grid-cols-4 xl:grid-cols-5" aria-label={t("gridLabel")}>
            {visible.map((m) => {
              const locked = isLocked(m);
              const canSelect = selectable.has(m.id);
              const blog = blogs.find((b) => b.slug === m.blog_slug);
              return (
                <li key={m.id} className="flex min-w-0 flex-col gap-2">
                  <div className="relative">
                    <button
                      type="button"
                      onClick={() => setSelectedId(m.id)}
                      aria-pressed={selectedId === m.id}
                      className={`relative block w-full aspect-square overflow-hidden rounded-[10px] border bg-surface md:aspect-[4/3] ${selectedId === m.id ? "border-primary" : "border-border"}`}
                    >
                      {/* eslint-disable-next-line @next/next/no-img-element -- external URL storage */}
                      <img src={m.url} alt={m.alt_text} className={`h-full w-full object-cover ${isMediaSensitive(m) ? "blur-xl" : ""}`} />
                      {!m.alt_text.trim() && <span className="absolute bottom-2 left-2 rounded bg-danger px-1.5 py-0.5 text-[11px] font-semibold text-white">{t("badge.noAlt")}</span>}
                      {locked && <span className="absolute bottom-2 right-2 rounded bg-foreground px-1.5 py-0.5 text-[11px] font-semibold text-background">{t("badge.locked")}</span>}
                      {!locked && <span className="absolute bottom-2 right-2 rounded bg-muted px-1.5 py-0.5 text-[11px] font-semibold text-background">{t("badge.unused")}</span>}
                      {isMediaSensitive(m) && <span className="absolute right-2 top-2 rounded bg-sensitive px-1.5 py-0.5 text-[11px] font-semibold text-white">{t("badge.sensitive")}</span>}
                    </button>
                    {blog?.writable && (
                      <input
                        type="checkbox"
                        className="absolute left-2 top-2 h-4 w-4 accent-primary"
                        checked={effective.has(m.id)}
                        disabled={!canSelect || busy}
                        onChange={() => toggle(m.id)}
                        aria-label={t("selectItem", { name: fileNameOf(m.url) })}
                        title={locked ? t("lockedReason") : undefined}
                      />
                    )}
                  </div>
                  <div className="flex flex-col gap-0.5 text-[13px] leading-snug">
                    {scope === "all" && (
                      <span className="truncate text-[11px] font-semibold uppercase tracking-[.04em] text-primary">{m.blog_title ?? m.blog_slug}</span>
                    )}
                    <span className="truncate font-medium">{m.alt_text || <span className="text-danger">{t("missingAlt")}</span>}</span>
                    <span className="truncate text-muted">
                      {t(m.first_used_at ? "usedOn" : "uploadedOn", { date: formatDate(mediaDate(m), locale, { day: "numeric", month: "short", year: "numeric" }) })}
                    </span>
                    <span className="truncate text-muted">
                      {m.used_in[0] ? usageText(m.used_in[0]) : t("notUsed")}
                      {m.size_bytes > 0 && ` · ${formatBytes(m.size_bytes)}`}
                    </span>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
        <ArchivePager page={pageData.page} pageCount={pageData.pageCount} onPageChange={view.setPage} />
      </div>

      {selected && (
        <DetailPanel
          key={selected.id}
          media={selected}
          canWrite={selectedBlog?.writable ?? false}
          isSolo={isSolo}
          locale={locale}
          busy={busy}
          scopeAll={scope === "all"}
          blogTitle={selectedBlog?.title ?? null}
          onClose={() => setSelectedId(null)}
          onSave={(payload) => run(() => onSave(selected, payload), t("saved"))}
          onEdit={onEdit && isEditable(selected) ? () => setEditing(true) : undefined}
          onDelete={async () => {
            const ok = await run(() => onDelete(selected), t("deleted"));
            if (ok) setSelectedId(null);
          }}
        />
      )}
      {editing && selected && onEdit && (
        <ImageEditor
          src={selected.url}
          alt={selected.alt_text}
          onSave={async (payload) => {
            await onEdit(selected, payload);
            notify(t("edited"));
          }}
          onClose={() => setEditing(false)}
        />
      )}
    </div>
  );

  /** Label of one reference: the kind, plus the title when the viewer may see it. */
  function usageText(u: ManagerMedia["used_in"][number]): string {
    const label = t(usageLabelKey(u.kind));
    return u.title ? `${label} · ${u.title}` : label;
  }
}

function DetailPanel({
  media,
  canWrite,
  isSolo,
  locale,
  busy,
  scopeAll,
  blogTitle,
  onClose,
  onSave,
  onDelete,
  onEdit,
}: {
  media: ManagerMedia;
  canWrite: boolean;
  isSolo: boolean;
  locale: string;
  busy: boolean;
  scopeAll: boolean;
  blogTitle: string | null;
  onClose: () => void;
  onSave: (payload: MediaMetadata) => Promise<boolean>;
  onDelete: () => Promise<void>;
  /** Present only for an image the editor accepts. */
  onEdit?: () => void;
}) {
  const t = useTranslations("MediaManager");
  const tc = useTranslations("Common");
  const tSensitivity = useTranslations("SensitivityCategories");
  const notify = useToast();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const [title, setTitle] = useState(media.title);
  const [alt, setAlt] = useState(media.alt_text);
  const [caption, setCaption] = useState(media.caption ?? "");
  const [categories, setCategories] = useState<SensitivityCategory[]>(media.categories);
  const [tags, setTags] = useState<string[]>(media.tags ?? []);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const tagsChanged = !sameTags(tags, media.tags ?? []);
  const locked = isLocked(media);
  const fileName = fileNameOf(media.url);

  // Move focus into the panel when it opens, so keyboard and screen reader users land on it.
  useEffect(() => {
    headingRef.current?.focus();
  }, []);

  async function copy(text: string, done: string) {
    try {
      await navigator.clipboard.writeText(text);
      notify(done);
    } catch {
      notify(t("copyFailed"), "danger");
    }
  }

  return (
    <aside aria-label={t("detail")} className="flex h-fit flex-col gap-4 rounded-xl border border-border bg-surface p-5 xl:sticky xl:top-6">
      <div className="flex items-start justify-between gap-3">
        <h2 ref={headingRef} tabIndex={-1} className="truncate font-mono text-xs text-muted outline-none focus-visible:ring-2 focus-visible:ring-primary">
          {fileName}
        </h2>
        <button type="button" onClick={onClose} className="rounded text-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary" aria-label={tc("close")}>
          ✕
        </button>
      </div>
      {/* eslint-disable-next-line @next/next/no-img-element -- external URL storage */}
      <img src={media.url} alt={media.alt_text} className="max-h-60 w-full rounded-lg border border-border object-contain" />

      <label className="flex flex-col gap-1.5 text-sm">
        <span className="text-xs font-semibold uppercase tracking-[.04em] text-muted">{t("title")}</span>
        <input
          value={title}
          maxLength={200}
          onChange={(e) => setTitle(e.target.value)}
          disabled={!canWrite}
          placeholder={t("titlePlaceholder")}
          className="rounded-lg border border-border bg-background px-3 py-2 text-sm text-foreground focus:border-primary focus:outline-none"
        />
      </label>
      <label className="flex flex-col gap-1.5 text-sm">
        <span className="text-xs font-semibold uppercase tracking-[.04em] text-muted">
          {t("alt")} <span className="text-danger">· {t("required")}</span>
        </span>
        <input
          value={alt}
          onChange={(e) => setAlt(e.target.value)}
          disabled={!canWrite}
          aria-required="true"
          className="rounded-lg border border-border bg-background px-3 py-2 text-sm text-foreground focus:border-primary focus:outline-none"
        />
      </label>
      <label className="flex flex-col gap-1.5 text-sm">
        <span className="text-xs font-semibold uppercase tracking-[.04em] text-muted">{t("caption")}</span>
        <input
          value={caption}
          onChange={(e) => setCaption(e.target.value)}
          disabled={!canWrite}
          placeholder={t("captionPlaceholder")}
          className="rounded-lg border border-border bg-background px-3 py-2 text-sm text-foreground focus:border-primary focus:outline-none"
        />
      </label>

      <TagsEditor own={tags} inherited={media.inherited_tags ?? []} onChange={setTags} disabled={!canWrite} />

      <div className="flex flex-col gap-1.5">
        <span className="text-xs font-semibold uppercase tracking-[.04em] text-muted">{t("warning")}</span>
        <div className="flex flex-wrap gap-1.5">
          <FilterChip active={categories.length === 0} onClick={() => canWrite && setCategories([])}>
            {t("none")}
          </FilterChip>
          {SENSITIVITY_CATEGORIES.map((c) => (
            <FilterChip
              key={c}
              active={categories.includes(c)}
              onClick={() => canWrite && setCategories((prev) => (prev.includes(c) ? prev.filter((x) => x !== c) : [...prev, c]))}
            >
              {tSensitivity(c)}
            </FilterChip>
          ))}
        </div>
        <span className="text-[13px] text-muted">
          {isSolo ? t("manualMarking") : `${t("autoModeration")}: ${media.is_sensitive ? t("flagged") : t("clean")} · ${t("neverLeaves")}`}
        </span>
      </div>

      <div className="flex flex-col gap-1 text-[13px]">
        <span className="text-xs font-semibold uppercase tracking-[.04em] text-muted">{t("usedIn")}</span>
        {media.used_in.length === 0 ? (
          <span className="text-muted">{t("notUsed")}</span>
        ) : (
          <ul className="flex flex-col gap-1">
            {media.used_in.map((u, i) => {
              const label = t(usageLabelKey(u.kind));
              return (
                <li key={`${u.kind}-${u.post_id ?? ""}-${i}`}>
                  {u.link ? (
                    <Link href={u.link} className="text-primary no-underline hover:underline">
                      {label}
                    </Link>
                  ) : (
                    <span>{label}</span>
                  )}
                  {u.title && <span className="text-muted"> · {u.title}</span>}
                </li>
              );
            })}
          </ul>
        )}
      </div>

      <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-[13px]">
        {scopeAll && blogTitle !== null && (
          <>
            <dt className="text-muted">{t("blogLabel")}</dt>
            <dd>{blogTitle}</dd>
          </>
        )}
        <dt className="text-muted">{t("uploadedLabel")}</dt>
        <dd>
          {formatDate(media.created_at, locale, { day: "numeric", month: "short", year: "numeric" })}
          {media.uploader_username && ` · @${media.uploader_username}`}
        </dd>
        {media.first_used_at && (
          <>
            <dt className="text-muted">{t("firstUsedLabel")}</dt>
            <dd>{formatDate(media.first_used_at, locale, { day: "numeric", month: "short", year: "numeric" })}</dd>
          </>
        )}
        <dt className="text-muted">{t("sizeLabel")}</dt>
        <dd>
          {media.size_bytes > 0 ? formatBytes(media.size_bytes) : "—"}
          {media.content_type && ` · ${media.content_type}`}
        </dd>
      </dl>

      <div className="flex flex-wrap items-center gap-2">
        {canWrite && (
          <Button
            size="sm"
            disabled={busy || !alt.trim()}
            onClick={() => void onSave({ alt_text: alt, title, caption, categories, ...(tagsChanged ? { tags } : {}) })}
          >
            {tc("save")}
          </Button>
        )}
        {canWrite && onEdit && (
          <Button size="sm" variant="secondary" className="min-h-11" disabled={busy} onClick={onEdit}>
            {t("editImage")}
          </Button>
        )}
        <Button size="sm" variant="secondary" onClick={() => void copy(media.url, t("urlCopied"))}>
          {t("copyUrl")}
        </Button>
        <Button size="sm" variant="secondary" onClick={() => void copy(markdownOf(media), t("markdownCopied"))}>
          {t("copyMarkdown")}
        </Button>
      </div>

      {canWrite && (
        <div className="flex flex-col gap-2 border-t border-border pt-4">
          {!confirmDelete ? (
            <Button size="sm" variant="ghost" disabled={busy || locked} title={locked ? t("deleteBlocked") : undefined} aria-describedby={locked ? "media-delete-reason" : undefined} onClick={() => setConfirmDelete(true)}>
              {tc("delete")}
            </Button>
          ) : (
            <div role="alertdialog" aria-labelledby="media-delete-title" className="flex flex-col gap-2 text-sm">
              <span id="media-delete-title">{t("deleteConfirm")}</span>
              <div className="flex gap-2">
                <Button size="sm" variant="danger" disabled={busy} onClick={() => void onDelete()}>
                  {tc("delete")}
                </Button>
                <Button size="sm" variant="ghost" onClick={() => setConfirmDelete(false)}>
                  {tc("cancel")}
                </Button>
              </div>
            </div>
          )}
          {locked && (
            <span id="media-delete-reason" className="text-[13px] text-muted">
              {t("deleteBlocked")}
            </span>
          )}
        </div>
      )}
    </aside>
  );
}
