"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { Input } from "@/components/ui/Field";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { AdminBlogDomain } from "@/lib/types";

/** Personal domains of every Space (`custom_domains` module): state, Space, owner, removal. */
export default function AdminDomainsPage() {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminDomains");
  const ts = useTranslations("SpaceDomain");
  const [rows, setRows] = useState<AdminBlogDomain[] | null>(null);
  const [query, setQuery] = useState("");
  const [unavailable, setUnavailable] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [removing, setRemoving] = useState<AdminBlogDomain | null>(null);

  const load = useCallback(
    (q: string) =>
      authFetch((token) => api.blogs.domain.adminList(token, q))
        .then(setRows)
        .catch((e) => {
          if (e instanceof ApiClientError && e.status === 404) setUnavailable(true);
          else setError(e instanceof Error ? e.message : String(e));
        }),
    [authFetch],
  );

  useEffect(() => {
    const timer = setTimeout(() => void load(query.trim()), 250);
    return () => clearTimeout(timer);
  }, [load, query]);

  async function remove(row: AdminBlogDomain) {
    setRemoving(null);
    setError(null);
    setMessage(null);
    try {
      await authFetch((token) => api.blogs.domain.adminRemove(token, row.id));
      setMessage(t("removed"));
      await load(query.trim());
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }

  return (
    <div className="flex max-w-5xl flex-col gap-6">
      <div className="flex flex-col gap-1.5">
        <h1 className="text-2xl font-semibold text-foreground">{t("title")}</h1>
        <p className="text-sm text-muted">{t("intro")}</p>
      </div>
      {unavailable ? (
        <Alert kind="info">{t("unavailable")}</Alert>
      ) : (
        <>
          <Input
            aria-label={t("search")}
            placeholder={t("search")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="max-w-sm"
          />
          {error && <Alert kind="error">{error}</Alert>}
          {message && <Alert kind="success">{message}</Alert>}
          {rows && rows.length === 0 && <p className="text-sm text-muted">{t("empty")}</p>}
          {rows && rows.length > 0 && (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="text-[12px] uppercase tracking-wide text-muted">
                  <tr>
                    <th className="py-2 pr-4">{t("domain")}</th>
                    <th className="py-2 pr-4">{t("space")}</th>
                    <th className="py-2 pr-4">{t("owner")}</th>
                    <th className="py-2 pr-4">{t("status")}</th>
                    <th className="py-2 pr-4">{t("created")}</th>
                    <th className="py-2" />
                  </tr>
                </thead>
                <tbody>
                  {rows.map((row) => (
                    <tr key={row.id} className="border-t border-border">
                      <td className="py-2 pr-4 font-mono">{row.domain}</td>
                      <td className="py-2 pr-4">
                        {row.blog_title} <span className="text-muted">/{row.blog_slug}</span>
                      </td>
                      <td className="py-2 pr-4">@{row.owner_username}</td>
                      <td className="py-2 pr-4">{row.active ? ts("status.active") : ts(`status.${row.status}`)}</td>
                      <td className="py-2 pr-4 text-muted">{new Date(row.created_at).toLocaleDateString()}</td>
                      <td className="py-2 text-right">
                        <Button size="sm" variant="secondary" onClick={() => setRemoving(row)}>
                          {t("remove")}
                        </Button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
      <ConfirmDialog
        open={!!removing}
        title={t("removeTitle")}
        body={t("removeBody")}
        confirmText={removing?.domain ?? ""}
        confirmLabel={t("remove")}
        onCancel={() => setRemoving(null)}
        onConfirm={() => removing && void remove(removing)}
      />
    </div>
  );
}
