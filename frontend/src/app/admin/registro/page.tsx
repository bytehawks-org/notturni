"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import {
  AUDIT_ACTIONS,
  AUDIT_CHANNELS,
  type AuditChannel,
  type AuditLogEntry,
} from "@/lib/types";

const PAGE_SIZE = 50;

function errorMessage(err: unknown, fallback: string): string {
  return err instanceof ApiClientError ? err.message : fallback;
}

export default function DashboardAuditLogPage() {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminAuditLog");
  const tc = useTranslations("Common");
  const [action, setAction] = useState("");
  const [channel, setChannel] = useState<AuditChannel | "">("");
  const [entries, setEntries] = useState<AuditLogEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [hasMore, setHasMore] = useState(false);

  const actionLabel = useCallback(
    (act: string): string => (t.has(`action.${act}`) ? t(`action.${act}`) : act),
    [t]
  );
  const targetLabel = useCallback(
    (entry: AuditLogEntry): string => {
      if (!entry.target_type) return t("none");
      return entry.target_id ? `${entry.target_type} · ${entry.target_id.slice(0, 8)}` : entry.target_type;
    },
    [t]
  );
  const blogAliasLabel = useCallback(
    (entry: AuditLogEntry): string => {
      const alias = entry.payload.blog_alias;
      return typeof alias === "string" && alias ? alias : t("none");
    },
    [t]
  );
  const detailsLabel = useCallback(
    (payload: Record<string, unknown>): string => (Object.keys(payload).length ? JSON.stringify(payload) : t("none")),
    [t]
  );

  const fetchPage = useCallback(
    (offset: number) =>
      authFetch((token) =>
        api.admin.listAuditLog(token, {
          action: action || undefined,
          channel: channel || undefined,
          limit: String(PAGE_SIZE),
          offset: String(offset),
        })
      ),
    [authFetch, action, channel]
  );

  // (Re)loads from the first page. Triggered when the filter changes.
  const load = useCallback(() => {
    fetchPage(0)
      .then((batch) => {
        setEntries(batch);
        setHasMore(batch.length === PAGE_SIZE);
        setError(null);
      })
      .catch((err) => setError(errorMessage(err, tc("unexpectedError"))));
  }, [fetchPage, tc]);

  useEffect(load, [load]);

  function loadMore() {
    fetchPage(entries?.length ?? 0)
      .then((batch) => {
        setEntries((prev) => [...(prev ?? []), ...batch]);
        setHasMore(batch.length === PAGE_SIZE);
      })
      .catch((err) => setError(errorMessage(err, tc("unexpectedError"))));
  }

  return (
    <div>
      <div className="mb-2 flex flex-wrap items-center justify-between gap-3">
        <h1 className="font-serif text-2xl text-foreground">{t("title")}</h1>
        <div className="flex gap-3">
          <select
            value={channel}
            onChange={(e) => setChannel(e.target.value as AuditChannel | "")}
            aria-label={t("filterChannel")}
            className="max-w-xs rounded-md border border-border bg-background px-3 py-2 text-sm text-foreground focus:outline-none focus:ring-2 focus:ring-primary/40"
          >
            <option value="">{t("allChannels")}</option>
            {AUDIT_CHANNELS.map((key) => (
              <option key={key} value={key}>
                {t(`channel.${key}`)}
              </option>
            ))}
          </select>
          <select
            value={action}
            onChange={(e) => setAction(e.target.value)}
            aria-label={t("filterAction")}
            className="max-w-xs rounded-md border border-border bg-background px-3 py-2 text-sm text-foreground focus:outline-none focus:ring-2 focus:ring-primary/40"
          >
            <option value="">{t("allActions")}</option>
            {AUDIT_ACTIONS.map((key) => (
              <option key={key} value={key}>
                {actionLabel(key)}
              </option>
            ))}
          </select>
        </div>
      </div>
      <p className="mb-6 text-sm text-muted">
        {t.rich("description", { b: (chunks) => <strong>{chunks}</strong> })}
      </p>
      {error && <Alert kind="error">{error}</Alert>}

      <div className="overflow-x-auto rounded-lg border border-border">
        <table className="w-full text-left text-sm">
          <thead className="border-b border-border text-muted">
            <tr>
              <th className="px-4 py-3 whitespace-nowrap">{t("col.when")}</th>
              <th className="px-4 py-3">{t("col.action")}</th>
              <th className="px-4 py-3 whitespace-nowrap">{t("col.channel")}</th>
              <th className="px-4 py-3">{t("col.actor")}</th>
              <th className="px-4 py-3">{t("col.target")}</th>
              <th className="px-4 py-3">{t("col.blogAlias")}</th>
              <th className="px-4 py-3 whitespace-nowrap">{t("col.ip")}</th>
              <th className="px-4 py-3">{t("col.details")}</th>
            </tr>
          </thead>
          <tbody>
            {entries?.map((entry) => (
              <tr key={entry.id} className="border-b border-border align-top last:border-0">
                <td className="px-4 py-3 whitespace-nowrap text-muted">
                  {new Date(entry.occurred_at).toLocaleString("it-IT")}
                </td>
                <td className="px-4 py-3 text-foreground">{actionLabel(entry.action)}</td>
                <td className="px-4 py-3 whitespace-nowrap text-muted">
                  {t(`channel.${entry.channel}`)}
                </td>
                <td className="px-4 py-3 text-muted">
                  {entry.actor_label ?? t(`actorType.${entry.actor_type}`)}
                </td>
                <td className="px-4 py-3 text-muted">{targetLabel(entry)}</td>
                <td className="px-4 py-3 text-muted">{blogAliasLabel(entry)}</td>
                <td className="px-4 py-3 whitespace-nowrap text-muted">{entry.ip ?? t("none")}</td>
                <td className="px-4 py-3 font-mono text-xs text-muted break-all">
                  {detailsLabel(entry.payload)}
                </td>
              </tr>
            ))}
            {entries !== null && entries.length === 0 && (
              <tr>
                <td colSpan={8} className="px-4 py-6 text-center text-muted">
                  {t("empty")}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>

      {hasMore && (
        <div className="mt-4 flex justify-center">
          <Button variant="secondary" onClick={loadMore}>
            {t("loadMore")}
          </Button>
        </div>
      )}
    </div>
  );
}
