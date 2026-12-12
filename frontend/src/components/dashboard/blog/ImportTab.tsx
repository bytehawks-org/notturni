"use client";

import { useLocale, useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { SegmentedControl, Toggle } from "@/components/ui/Controls";
import { FieldGroup, FieldHelp, Input, Label } from "@/components/ui/Field";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError, api, type ImportInput } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { formatDateTime } from "@/lib/format";
import type { ImportFormat, ImportJob, ImportMapping, ImportOptions, ImportPreview } from "@/lib/types";

import { errorMessage } from "./shared";

const POLL_MS = 3000;

export const IMPORT_FORMATS: ImportFormat[] = ["wordpress", "ghost", "drupal", "joomla", "csv", "json", "xml"];
/** Formats read through a field mapping (a preset for Drupal and Joomla). */
const MAPPED: ImportFormat[] = ["drupal", "joomla", "csv", "json", "xml"];
const GENERIC: ImportFormat[] = ["csv", "json", "xml"];
/** Fields of a post a mapping can fill, as the backend accepts them. */
export const IMPORT_TARGETS = [
  "title",
  "content",
  "slug",
  "excerpt",
  "status",
  "published_at",
  "tags",
  "category",
  "cover_image",
  "locale",
] as const;

type Editor = Record<string, string[]>;

const toEditor = (m: ImportMapping | null): Editor =>
  Object.fromEntries(Object.entries(m ?? {}).map(([k, v]) => [k, Array.isArray(v) ? v : [v]]));

function toMapping(editor: Editor): ImportMapping {
  const out: ImportMapping = {};
  for (const [target, sources] of Object.entries(editor)) {
    const list = sources.filter(Boolean);
    if (list.length) out[target] = list.length === 1 ? list[0] : list;
  }
  return out;
}

const active = (j: ImportJob) => j.status === "queued" || j.status === "running";

/** Import of contents into the Space (owner only, module `import`). The file is read once for the
 * preview (nothing is saved), then the import runs in the worker: the list below follows it. */
export function ImportTab({ blogSlug }: { blogSlug: string }) {
  const { authFetch } = useAuth();
  const t = useTranslations("ImportTab");
  const tc = useTranslations("Common");
  const locale = useLocale();
  const notify = useToast();

  const [jobs, setJobs] = useState<ImportJob[] | null>(null);
  const [unavailable, setUnavailable] = useState(false);
  const [format, setFormat] = useState<ImportFormat>("wordpress");
  const [file, setFile] = useState<File | null>(null);
  const [keepStatus, setKeepStatus] = useState<"keep" | "draft">("keep");
  const [onConflict, setOnConflict] = useState<"skip" | "rename">("skip");
  const [importMedia, setImportMedia] = useState(true);
  const [includePages, setIncludePages] = useState(false);
  const [baseUrl, setBaseUrl] = useState("");
  const [contentFormat, setContentFormat] = useState<"html" | "markdown" | "text">("html");
  const [records, setRecords] = useState("");
  const [editor, setEditor] = useState<Editor>({});
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const mapped = MAPPED.includes(format);
  const generic = GENERIC.includes(format);
  const mappingReady = !mapped || ((editor.title ?? []).some(Boolean) && (editor.content ?? []).some(Boolean));
  const running = jobs?.some(active) ?? false;

  const load = useCallback(() => {
    authFetch((token) => api.imports.list(token, blogSlug))
      .then(setJobs)
      .catch((err) => {
        // the module is off: the routes are not mounted
        if (err instanceof ApiClientError && err.status === 404) setUnavailable(true);
        else setError(errorMessage(err, tc("unexpectedError")));
      });
  }, [authFetch, blogSlug, tc]);
  useEffect(load, [load]);

  useEffect(() => {
    if (!running) return;
    const timer = setInterval(load, POLL_MS);
    return () => clearInterval(timer);
  }, [running, load]);

  // a new file or format starts over: the preview and the mapping belong to the previous one
  const reset = () => {
    setPreview(null);
    setEditor({});
    setError(null);
  };

  function options(): ImportOptions {
    return {
      status: keepStatus,
      on_conflict: onConflict,
      import_media: importMedia,
      include_pages: format === "wordpress" ? includePages : undefined,
      base_url: baseUrl.trim() || undefined,
      content_format: generic ? contentFormat : undefined,
      records: (format === "json" || format === "xml") && records.trim() ? records.trim() : undefined,
    };
  }

  function input(): ImportInput | null {
    if (!file) return null;
    const mapping = mapped && Object.keys(editor).length ? toMapping(editor) : null;
    return { file, format, mapping, options: options() };
  }

  async function runPreview() {
    const body = input();
    if (!body) return;
    setBusy(true);
    setError(null);
    try {
      const result = await authFetch((token) => api.imports.preview(token, blogSlug, body));
      setPreview(result);
      if (result.mapping) setEditor(toEditor(result.mapping));
    } catch (err) {
      setPreview(null);
      setError(errorMessage(err, tc("unexpectedError")));
    } finally {
      setBusy(false);
    }
  }

  async function start() {
    const body = input();
    if (!body) return;
    setBusy(true);
    setError(null);
    try {
      const job = await authFetch((token) => api.imports.create(token, blogSlug, body));
      setJobs((list) => [job, ...(list ?? [])]);
      setPreview(null);
      notify(t("queued"));
    } catch (err) {
      setError(errorMessage(err, tc("unexpectedError")));
    } finally {
      setBusy(false);
    }
  }

  const setSource = (target: string, index: number, value: string) =>
    setEditor((e) => {
      const list = [...(e[target] ?? [""])];
      list[index] = value;
      return { ...e, [target]: list };
    });

  if (unavailable) return <Alert kind="info">{t("unavailable")}</Alert>;
  if (!jobs) return error ? <Alert kind="error">{error}</Alert> : <SkeletonRows rows={4} />;

  const selectClass =
    "w-full rounded-lg border border-border bg-surface px-3 py-2.5 text-sm text-foreground focus:outline-none focus:border-primary focus:ring-[3px] focus:ring-primary/20";

  return (
    <div className="flex max-w-3xl flex-col gap-6">
      <p className="text-sm text-muted">{t("intro")}</p>

      <Card>
        <CardTitle>{t("newTitle")}</CardTitle>
        <div className="mt-4 flex flex-col gap-4">
          <FieldGroup>
            <Label htmlFor="import-format">{t("format")}</Label>
            <select
              id="import-format"
              value={format}
              onChange={(e) => {
                setFormat(e.target.value as ImportFormat);
                reset();
              }}
              className={selectClass}
              aria-describedby="import-format-help"
            >
              {IMPORT_FORMATS.map((f) => (
                <option key={f} value={f}>
                  {t(`formats.${f}`)}
                </option>
              ))}
            </select>
            <FieldHelp id="import-format-help">{t(`formatHelp.${format}`)}</FieldHelp>
          </FieldGroup>

          <FieldGroup>
            <Label htmlFor="import-file">{t("file")}</Label>
            <input
              id="import-file"
              type="file"
              onChange={(e) => {
                setFile(e.target.files?.[0] ?? null);
                reset();
              }}
              className="text-sm"
            />
          </FieldGroup>

          <div className="grid gap-4 sm:grid-cols-2">
            <FieldGroup>
              <Label>{t("statusLabel")}</Label>
              <SegmentedControl
                value={keepStatus}
                onChange={setKeepStatus}
                options={[
                  { value: "keep", label: t("statusKeep") },
                  { value: "draft", label: t("statusDraft") },
                ]}
              />
            </FieldGroup>
            <FieldGroup>
              <Label>{t("conflictLabel")}</Label>
              <SegmentedControl
                value={onConflict}
                onChange={setOnConflict}
                options={[
                  { value: "skip", label: t("conflictSkip") },
                  { value: "rename", label: t("conflictRename") },
                ]}
              />
            </FieldGroup>
          </div>

          <Toggle checked={importMedia} onChange={setImportMedia} label={t("importMedia")} />
          {format === "wordpress" && <Toggle checked={includePages} onChange={setIncludePages} label={t("includePages")} />}

          <FieldGroup>
            <Label htmlFor="import-base-url">{t("baseUrl")}</Label>
            <Input
              id="import-base-url"
              type="url"
              value={baseUrl}
              onChange={(e) => setBaseUrl(e.target.value)}
              placeholder="https://example.com"
              aria-describedby="import-base-url-help"
            />
            <FieldHelp id="import-base-url-help">{t("baseUrlHelp")}</FieldHelp>
          </FieldGroup>

          {generic && (
            <div className="grid gap-4 sm:grid-cols-2">
              <FieldGroup>
                <Label htmlFor="import-content-format">{t("contentFormat")}</Label>
                <select
                  id="import-content-format"
                  value={contentFormat}
                  onChange={(e) => setContentFormat(e.target.value as "html" | "markdown" | "text")}
                  className={selectClass}
                >
                  {(["html", "markdown", "text"] as const).map((f) => (
                    <option key={f} value={f}>
                      {t(`contentFormats.${f}`)}
                    </option>
                  ))}
                </select>
              </FieldGroup>
              {format !== "csv" && (
                <FieldGroup>
                  <Label htmlFor="import-records">{t("records")}</Label>
                  <Input
                    id="import-records"
                    value={records}
                    onChange={(e) => setRecords(e.target.value)}
                    aria-describedby="import-records-help"
                  />
                  <FieldHelp id="import-records-help">{t(format === "json" ? "recordsHelpJson" : "recordsHelpXml")}</FieldHelp>
                </FieldGroup>
              )}
            </div>
          )}

          {mapped && preview && preview.fields.length > 0 && (
            <fieldset className="flex flex-col gap-2">
              <legend className="mb-2 text-sm font-medium text-foreground">{t("mappingTitle")}</legend>
              <p className="text-[13px] text-muted">{t("mappingHelp")}</p>
              {IMPORT_TARGETS.map((target) => {
                const sources = editor[target]?.length ? editor[target] : [""];
                return (
                  <div key={target} className="grid items-center gap-2 sm:grid-cols-[160px_minmax(0,1fr)]">
                    <span className="text-sm">
                      {t(`targets.${target}`)}
                      {(target === "title" || target === "content") && <span className="text-danger"> *</span>}
                    </span>
                    <div className="flex flex-wrap items-center gap-2">
                      {sources.map((source, index) => (
                        <select
                          key={index}
                          aria-label={`${t(`targets.${target}`)} ${index + 1}`}
                          value={source}
                          onChange={(e) => setSource(target, index, e.target.value)}
                          className={`${selectClass} sm:w-auto`}
                        >
                          <option value="">{t("unmapped")}</option>
                          {preview.fields.map((f) => (
                            <option key={f} value={f}>
                              {f}
                            </option>
                          ))}
                          {source && !preview.fields.includes(source) && <option value={source}>{source}</option>}
                        </select>
                      ))}
                      {target === "content" && (
                        <Button type="button" variant="secondary" size="sm" onClick={() => setSource(target, sources.length, "")}>
                          {t("addSource")}
                        </Button>
                      )}
                    </div>
                  </div>
                );
              })}
            </fieldset>
          )}

          {error && <Alert kind="error">{error}</Alert>}

          <div className="flex flex-wrap gap-2">
            <Button type="button" variant="secondary" onClick={runPreview} disabled={busy || !file}>
              {preview ? t("previewAgain") : t("preview")}
            </Button>
            <Button
              type="button"
              onClick={start}
              disabled={busy || !file || !preview || preview.items.length === 0 || !mappingReady || running}
            >
              {t("start")}
            </Button>
          </div>
          {running && <p className="text-[13px] text-muted">{t("oneAtATime")}</p>}
        </div>
      </Card>

      {preview && (
        <Card>
          <CardTitle>{t("previewTitle", { total: preview.total })}</CardTitle>
          {preview.warnings.length > 0 && (
            <ul className="mt-3 list-disc pl-5 text-[13px] text-muted">
              {preview.warnings.map((w) => (
                <li key={w}>{w}</li>
              ))}
            </ul>
          )}
          <ul className="mt-3 flex flex-col divide-y divide-border">
            {preview.items.map((item, index) => (
              <li key={index} className="py-3 text-sm">
                <div className="font-medium text-foreground">{item.title || t("untitled")}</div>
                {item.error ? (
                  <div className="text-danger">{item.error}</div>
                ) : (
                  <>
                    <div className="mt-0.5 flex flex-wrap gap-x-3 text-[13px] text-muted">
                      <span>{t(`itemStatus.${item.status}`)}</span>
                      {item.published_at && <span>{formatDateTime(item.published_at, locale)}</span>}
                      {item.category && <span>{item.category}</span>}
                      {item.tags.length > 0 && <span>#{item.tags.join(" #")}</span>}
                    </div>
                    {item.excerpt && <p className="mt-1 line-clamp-3 text-[13px] text-muted">{item.excerpt}</p>}
                  </>
                )}
              </li>
            ))}
          </ul>
        </Card>
      )}

      <Card>
        <CardTitle>{t("historyTitle")}</CardTitle>
        {jobs.length === 0 ? (
          <p className="mt-3 text-sm text-muted">{t("noJobs")}</p>
        ) : (
          <ul className="mt-3 flex flex-col divide-y divide-border">
            {jobs.map((job) => (
              <li key={job.id} className="py-3 text-sm" data-testid="import-job">
                <div className="flex flex-wrap items-baseline justify-between gap-2">
                  <span className="font-medium text-foreground">
                    {job.filename} <span className="text-muted">· {t(`formats.${job.format}`)}</span>
                  </span>
                  <span className={job.status === "failed" ? "text-danger" : "text-muted"}>{t(`jobStatus.${job.status}`)}</span>
                </div>
                <div className="mt-0.5 text-[13px] text-muted">
                  {formatDateTime(job.created_at, locale)} ·{" "}
                  {t("counts", {
                    processed: job.processed,
                    total: job.items_total,
                    created: job.created_count,
                    skipped: job.skipped_count,
                    failed: job.failed_count,
                  })}
                  {(job.media_imported > 0 || job.media_failed > 0) &&
                    ` · ${t("mediaCounts", { imported: job.media_imported, failed: job.media_failed })}`}
                </div>
                {job.error && (
                  <div className="mt-2">
                    <Alert kind="error">{job.error}</Alert>
                  </div>
                )}
                {job.errors.length > 0 && (
                  <details className="mt-2 text-[13px]">
                    <summary className="cursor-pointer text-muted">{t("itemErrors", { count: job.errors.length })}</summary>
                    <ul className="mt-1 flex flex-col gap-1 pl-4">
                      {job.errors.map((e) => (
                        <li key={e.index}>
                          <span className="text-muted">#{e.index + 1}</span> {e.title || t("untitled")}: {e.error}
                        </li>
                      ))}
                    </ul>
                  </details>
                )}
              </li>
            ))}
          </ul>
        )}
      </Card>
    </div>
  );
}
