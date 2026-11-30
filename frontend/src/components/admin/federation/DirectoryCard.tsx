"use client";

import { useLocale, useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle, SectionLabel } from "@/components/ui/Card";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { SkeletonRows } from "@/components/ui/States";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { formatDateTime } from "@/lib/format";
import { siteHost } from "@/lib/site";
import type { AdminDirectory, DirectoryTakeover, FederationLink } from "@/lib/types";

import { DirectoryEntries } from "./DirectoryEntries";
import { useFederationError } from "./errors";

/**
 * Directory section of the federation page (platform only). It shows the configuration, the registration,
 * the stored copy and the entries, and it hosts the manual takeover. Nothing here changes state without a click.
 */
export function DirectoryCard({
  links,
  onRequestLink,
}: {
  links: FederationLink[];
  /** Pre-fills the link request form. Sends nothing. */
  onRequestLink: (fqdn: string) => void;
}) {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminFederation.directory");
  const locale = useLocale();
  const errorText = useFederationError();
  const [directory, setDirectory] = useState<AdminDirectory | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [takeoverOpen, setTakeoverOpen] = useState(false);
  const [takeoverResult, setTakeoverResult] = useState<DirectoryTakeover | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(
    () =>
      authFetch((token) => api.federation.directory(token))
        .then((data) => {
          setDirectory(data);
          setLoadError(null);
        })
        .catch((err) => setLoadError(errorText(err))),
    [authFetch, errorText]
  );

  useEffect(() => {
    void load();
  }, [load]);

  /** A readable text for a code of the copy, the registration or the removals. Unknown codes show as they are. */
  function codeText(code: string | null): string {
    if (!code) return "";
    const http = /^http_(\d{3})$/.exec(code);
    if (http) return t("codes.http", { status: http[1] });
    return t.has(`codes.${code}`) ? t(`codes.${code}`) : t("codes.unknown", { code });
  }

  /** Coarse age: minutes, hours or days. */
  function ageText(seconds: number): string {
    if (seconds < 3600) return t("age.minutes", { count: Math.floor(seconds / 60) });
    if (seconds < 86400) return t("age.hours", { count: Math.floor(seconds / 3600) });
    return t("age.days", { count: Math.floor(seconds / 86400) });
  }

  async function takeover() {
    setTakeoverOpen(false);
    setBusy(true);
    setActionError(null);
    setTakeoverResult(null);
    try {
      setTakeoverResult(await authFetch((token) => api.federation.takeoverDirectory(token)));
    } catch (err) {
      setActionError(errorText(err));
    }
    await load();
    setBusy(false);
  }

  if (loadError) {
    return (
      <Card className="flex flex-col gap-4">
        <CardTitle>{t("title")}</CardTitle>
        <Alert kind="error">{loadError}</Alert>
      </Card>
    );
  }
  if (directory === null) {
    return (
      <Card className="flex flex-col gap-4">
        <CardTitle>{t("title")}</CardTitle>
        <SkeletonRows rows={3} />
      </Card>
    );
  }

  const { config, registration, replica, sync } = directory;
  const urlText =
    config.url_error === "url_invalid"
      ? t("config.urlInvalid")
      : config.url_error === "url_is_local"
        ? t("config.urlLocal")
        : config.url === ""
          ? t("config.urlEmpty")
          : config.url;
  const registrationText =
    registration.status === "registered"
      ? t("registration.registered", {
          authority: registration.authority ?? "",
          date: registration.registered_at ? formatDateTime(registration.registered_at, locale) : "",
        })
      : registration.status === "failed"
        ? t("registration.failed", { error: codeText(registration.last_error) })
        : registration.status === "pending"
          ? t("registration.pending", { authority: registration.authority ?? "" })
          : t("registration.disabled");

  return (
    <Card className="flex flex-col gap-5">
      <div className="flex flex-col gap-2">
        <CardTitle>{t("title")}</CardTitle>
        <p className="text-sm text-muted">{t("intro")}</p>
      </div>

      <section aria-label={t("config.title")} className="flex flex-col gap-1.5 text-sm">
        <SectionLabel>{t("config.title")}</SectionLabel>
        <p className="break-all text-foreground">{t("config.url", { url: urlText })}</p>
        <p className="text-muted">{config.register ? t("config.registerOn") : t("config.registerOff")}</p>
        <p className="text-muted">{config.authority_key ? t("config.pinned") : t("config.notPinned")}</p>
        {config.is_authority && <Alert kind="info">{t("config.isAuthority")}</Alert>}
      </section>

      <section aria-label={t("registration.title")} className="flex flex-col gap-1.5 text-sm">
        <SectionLabel>{t("registration.title")}</SectionLabel>
        <p className={registration.status === "failed" ? "text-danger" : "text-foreground"}>{registrationText}</p>
        {registration.last_attempt_at && (
          <p className="text-xs text-muted">
            {t("registration.lastAttempt", { date: formatDateTime(registration.last_attempt_at, locale) })}
          </p>
        )}
        {directory.pending_removals.length > 0 && (
          <div className="flex flex-col gap-1 pt-2">
            <p className="font-semibold text-foreground">{t("registration.removalsTitle")}</p>
            <p className="text-xs text-muted">{t("registration.removalsNote")}</p>
            <ul className="flex flex-col gap-1">
              {directory.pending_removals.map((r) => (
                <li key={r.authority} className="break-all text-sm text-muted">
                  {t("registration.removalRow", { authority: r.authority, error: codeText(r.last_error) })}
                </li>
              ))}
            </ul>
          </div>
        )}
      </section>

      <section aria-label={t("copy.title")} className="flex flex-col gap-1.5 text-sm">
        <SectionLabel>{t("copy.title")}</SectionLabel>
        {!config.url ? (
          <p className="text-muted">{t("copy.disabled")}</p>
        ) : replica === null ? (
          <p className="text-muted">{t("copy.none")}</p>
        ) : (
          <>
            <p className="break-all text-foreground">
              {t("copy.summary", { authority: replica.authority, seq: replica.seq, entries: replica.entries })}
            </p>
            <p className="text-muted">{t("copy.age", { age: ageText(replica.age_seconds) })}</p>
            {replica.stale && <Alert kind="error">{t("copy.stale")}</Alert>}
          </>
        )}
        {sync?.last_error && <Alert kind="error">{t("copy.syncError", { error: codeText(sync.last_error) })}</Alert>}
        {sync?.next_attempt_at && (
          <p className="text-xs text-muted">{t("copy.next", { date: formatDateTime(sync.next_attempt_at, locale) })}</p>
        )}
        {directory.entries_source && <p className="text-xs text-muted">{t(`copy.source.${directory.entries_source}`)}</p>}
      </section>

      <section aria-label={t("takeover.title")} className="flex flex-col gap-3 border-t border-border pt-4 text-sm">
        <SectionLabel>{t("takeover.title")}</SectionLabel>
        {!config.is_authority ? (
          <Alert kind="info">{t("takeover.off")}</Alert>
        ) : replica === null ? (
          <p className="text-muted">{t("takeover.noCopy")}</p>
        ) : (
          <>
            <p className="text-muted">{t("takeover.note")}</p>
            <div>
              <Button variant="danger" size="sm" disabled={busy} onClick={() => setTakeoverOpen(true)}>
                {t("takeover.action")}
              </Button>
            </div>
          </>
        )}
        {actionError && <Alert kind="error">{actionError}</Alert>}
        {takeoverResult && (
          <div role="status" className="flex flex-col gap-1 rounded-md border border-border p-3">
            <p className="font-semibold text-foreground">
              {t("takeover.done", {
                seq: takeoverResult.seq,
                previous: takeoverResult.previous_authority,
                previousSeq: takeoverResult.previous_seq,
              })}
            </p>
            <p className="text-muted">
              {t("takeover.counts", {
                imported: takeoverResult.imported,
                blocked: takeoverResult.skipped_blocked,
                limit: takeoverResult.skipped_domain_limit,
              })}
            </p>
            {takeoverResult.replica_expired && (
              <p className="text-danger">{t("takeover.replicaExpired", { age: ageText(takeoverResult.replica_age_seconds) })}</p>
            )}
            <p className="text-foreground">{t("takeover.instruction")}</p>
          </div>
        )}
      </section>

      <section aria-label={t("entries.title")} className="flex flex-col gap-3 border-t border-border pt-4">
        <SectionLabel>{t("entries.title")}</SectionLabel>
        <DirectoryEntries
          entries={directory.entries}
          links={links}
          self={siteHost()}
          locale={locale}
          onRequestLink={onRequestLink}
        />
      </section>

      {/* Mounted only while open: the typed text never carries over to another confirmation. */}
      {takeoverOpen && replica && (
        <ConfirmDialog
          open
          title={t("takeover.confirmTitle")}
          body={[t("takeover.confirmBody"), replica.stale ? t("takeover.confirmStale", { age: ageText(replica.age_seconds) }) : ""]
            .filter(Boolean)
            .join(" ")}
          confirmText={replica.authority}
          confirmLabel={t("takeover.confirmLabel")}
          onCancel={() => setTakeoverOpen(false)}
          onConfirm={() => void takeover()}
        />
      )}
    </Card>
  );
}
