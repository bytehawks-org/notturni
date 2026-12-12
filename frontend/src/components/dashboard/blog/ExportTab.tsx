"use client";

import { useLocale, useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { SegmentedControl, Toggle } from "@/components/ui/Controls";
import { FieldGroup, FieldHelp, Label } from "@/components/ui/Field";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { formatDateTime } from "@/lib/format";
import type { ExportJob, ImportFormat } from "@/lib/types";

import { IMPORT_FORMATS } from "./ImportTab";
import { errorMessage } from "./shared";

const POLL_MS = 3000;
const GENERIC: ImportFormat[] = ["csv", "json", "xml"];

function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

const active = (j: ExportJob) => j.status === "queued" || j.status === "running";

/** Export of the Space as a ZIP archive (owner only, module `export`). The archive is prepared in the
 * worker; the list follows it and offers the download until it expires. */
export function ExportTab({ blogSlug }: { blogSlug: string }) {
  const { authFetch } = useAuth();
  const t = useTranslations("ExportTab");
  const ti = useTranslations("ImportTab");
  const tc = useTranslations("Common");
  const locale = useLocale();
  const notify = useToast();

  const [jobs, setJobs] = useState<ExportJob[] | null>(null);
  const [unavailable, setUnavailable] = useState(false);
  const [format, setFormat] = useState<ImportFormat>("wordpress");
  const [contentFormat, setContentFormat] = useState<"markdown" | "html">("markdown");
  const [includeDrafts, setIncludeDrafts] = useState(true);
  const [includeMedia, setIncludeMedia] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const running = jobs?.some(active) ?? false;

  const load = useCallback(() => {
    authFetch((token) => api.exports.list(token, blogSlug))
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

  async function start() {
    setBusy(true);
    setError(null);
    try {
      const job = await authFetch((token) =>
        api.exports.create(token, blogSlug, {
          format,
          content_format: GENERIC.includes(format) ? contentFormat : undefined,
          include_drafts: includeDrafts,
          include_media: includeMedia,
        })
      );
      setJobs((list) => [job, ...(list ?? [])]);
      notify(t("queued"));
    } catch (err) {
      setError(errorMessage(err, tc("unexpectedError")));
    } finally {
      setBusy(false);
    }
  }

  async function download(job: ExportJob) {
    setError(null);
    try {
      const blob = await authFetch(async (token) => {
        const res = await fetch(api.exports.downloadUrl(blogSlug, job.id), { headers: { Authorization: `Bearer ${token}` } });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return res.blob();
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${blogSlug}-${job.format}.zip`;
      a.click();
      URL.revokeObjectURL(url);
    } catch {
      setError(t("downloadFailed"));
    }
  }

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
            <Label htmlFor="export-format">{t("format")}</Label>
            <select
              id="export-format"
              value={format}
              onChange={(e) => setFormat(e.target.value as ImportFormat)}
              className={selectClass}
              aria-describedby="export-format-help"
            >
              {IMPORT_FORMATS.map((f) => (
                <option key={f} value={f}>
                  {ti(`formats.${f}`)}
                </option>
              ))}
            </select>
            <FieldHelp id="export-format-help">{t(`formatHelp.${format}`)}</FieldHelp>
          </FieldGroup>

          {GENERIC.includes(format) && (
            <FieldGroup>
              <Label>{t("contentFormat")}</Label>
              <SegmentedControl
                value={contentFormat}
                onChange={setContentFormat}
                options={[
                  { value: "markdown", label: "Markdown" },
                  { value: "html", label: "HTML" },
                ]}
              />
            </FieldGroup>
          )}

          <Toggle checked={includeDrafts} onChange={setIncludeDrafts} label={t("includeDrafts")} />
          <Toggle checked={includeMedia} onChange={setIncludeMedia} label={t("includeMedia")} />

          {error && <Alert kind="error">{error}</Alert>}

          <div>
            <Button type="button" onClick={start} disabled={busy || running}>
              {t("start")}
            </Button>
          </div>
          {running && <p className="text-[13px] text-muted">{t("oneAtATime")}</p>}
        </div>
      </Card>

      <Card>
        <CardTitle>{t("historyTitle")}</CardTitle>
        {jobs.length === 0 ? (
          <p className="mt-3 text-sm text-muted">{t("noJobs")}</p>
        ) : (
          <ul className="mt-3 flex flex-col divide-y divide-border">
            {jobs.map((job) => (
              <li key={job.id} className="flex flex-wrap items-center justify-between gap-3 py-3 text-sm">
                <div className="min-w-0">
                  <div className="font-medium text-foreground">
                    {ti(`formats.${job.format}`)}{" "}
                    <span className={job.status === "failed" ? "text-danger" : "font-normal text-muted"}>
                      · {t(`status.${job.status}`)}
                    </span>
                  </div>
                  <div className="mt-0.5 text-[13px] text-muted">
                    {formatDateTime(job.created_at, locale)}
                    {job.status === "done" &&
                      ` · ${t("counts", { items: job.items_count, media: job.media_count, size: formatBytes(job.file_size) })}`}
                    {job.media_skipped > 0 && ` · ${t("mediaSkipped", { count: job.media_skipped })}`}
                    {job.downloadable && job.expires_at && ` · ${t("expires", { date: formatDateTime(job.expires_at, locale) })}`}
                  </div>
                  {job.error && <div className="mt-1 text-[13px] text-danger">{job.error}</div>}
                </div>
                {job.downloadable && (
                  <Button type="button" variant="secondary" size="sm" onClick={() => download(job)}>
                    {t("download")}
                  </Button>
                )}
              </li>
            ))}
          </ul>
        )}
      </Card>
    </div>
  );
}
