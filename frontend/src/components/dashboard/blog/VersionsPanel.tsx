"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { Input, Label } from "@/components/ui/Field";
import { useToast } from "@/components/ui/Toast";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { DocVersion } from "@/lib/types";

import { errorMessage } from "./shared";

/** Same rule as the backend (`modules/wiki/src/versions.rs`). */
export const VERSION_SLUG_RE = /^[a-z0-9][a-z0-9._-]{0,39}$/;

/** Versions of the documentation of a wiki/docs Space: read-only snapshots of the published pages, readable at
 * `/{space}/versioni/{slug}` next to the current pages. */
export function VersionsPanel({ blogSlug, canWrite }: { blogSlug: string; canWrite: boolean }) {
  const { accessToken, authFetch } = useAuth();
  const t = useTranslations("VersionsPanel");
  const notify = useToast();
  const [versions, setVersions] = useState<DocVersion[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [slug, setSlug] = useState("");
  const [label, setLabel] = useState("");
  const [busy, setBusy] = useState(false);
  const [editing, setEditing] = useState<{ slug: string; label: string } | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);

  const load = useCallback(() => {
    api.wiki
      .versions(accessToken, blogSlug)
      .then(setVersions)
      .catch((err) => setError(errorMessage(err)));
  }, [blogSlug, accessToken]);
  useEffect(load, [load]);

  async function run(action: () => Promise<unknown>, done: string) {
    setBusy(true);
    setError(null);
    try {
      await action();
      notify(done);
      load();
      return true;
    } catch (err) {
      setError(errorMessage(err));
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function create() {
    const ok = await run(
      () => authFetch((token) => api.wiki.createVersion(token, blogSlug, { slug: slug.trim(), label: label.trim() })),
      t("created"),
    );
    if (ok) {
      setSlug("");
      setLabel("");
    }
  }

  const slugOk = VERSION_SLUG_RE.test(slug.trim());

  return (
    <section className="mt-6 flex flex-col gap-3 border-t border-border pt-6">
      <h2 className="font-serif text-xl">{t("title")}</h2>
      <p className="text-sm text-muted">{t("hint")}</p>
      {error && <Alert kind="error">{error}</Alert>}
      {versions && versions.length === 0 && <p className="text-sm text-muted">{t("empty")}</p>}
      {versions && versions.length > 0 && (
        <ul className="flex flex-col divide-y divide-border rounded-xl border border-border bg-surface">
          {versions.map((v) => (
            <li key={v.slug} className="flex flex-wrap items-center gap-3 px-3 py-2 text-sm">
              {editing?.slug === v.slug ? (
                <form
                  className="flex flex-1 items-center gap-2"
                  onSubmit={async (e) => {
                    e.preventDefault();
                    const ok = await run(
                      () => authFetch((token) => api.wiki.renameVersion(token, blogSlug, v.slug, editing.label.trim())),
                      t("renamed"),
                    );
                    if (ok) setEditing(null);
                  }}
                >
                  <Input
                    aria-label={t("label")}
                    value={editing.label}
                    maxLength={80}
                    onChange={(e) => setEditing({ slug: v.slug, label: e.target.value })}
                    autoFocus
                  />
                  <Button size="sm" type="submit" disabled={busy || !editing.label.trim()}>
                    {t("save")}
                  </Button>
                  <Button size="sm" variant="secondary" type="button" onClick={() => setEditing(null)}>
                    {t("cancel")}
                  </Button>
                </form>
              ) : (
                <>
                  <a href={`/${blogSlug}/versioni/${encodeURIComponent(v.slug)}`} className="min-w-0 flex-1 truncate text-foreground no-underline hover:underline">
                    {v.label}
                    <span className="ml-2 font-mono text-xs text-muted">{v.slug}</span>
                  </a>
                  <span className="text-xs text-muted">{t("pages", { count: v.pages })}</span>
                  {canWrite && (
                    <span className="flex gap-2">
                      <Button size="sm" variant="secondary" onClick={() => setEditing({ slug: v.slug, label: v.label })}>
                        {t("rename")}
                      </Button>
                      <Button size="sm" variant="danger" onClick={() => setDeleting(v.slug)}>
                        {t("delete")}
                      </Button>
                    </span>
                  )}
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      {canWrite && (
        <form
          className="flex flex-wrap items-end gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            void create();
          }}
        >
          <div className="flex flex-col gap-1">
            <Label htmlFor="version-slug">{t("slug")}</Label>
            <Input id="version-slug" value={slug} maxLength={40} placeholder="v1" onChange={(e) => setSlug(e.target.value.toLowerCase())} className="w-32 font-mono" />
          </div>
          <div className="flex min-w-48 flex-1 flex-col gap-1">
            <Label htmlFor="version-label">{t("label")}</Label>
            <Input id="version-label" value={label} maxLength={80} placeholder={t("labelPlaceholder")} onChange={(e) => setLabel(e.target.value)} />
          </div>
          <Button type="submit" disabled={busy || !slugOk || !label.trim()}>
            {t("create")}
          </Button>
          {slug.trim() !== "" && !slugOk && <p className="w-full text-xs text-danger">{t("slugInvalid")}</p>}
        </form>
      )}
      <ConfirmDialog
        open={deleting !== null}
        title={t("deleteTitle")}
        body={t("deleteBody")}
        confirmText={deleting ?? ""}
        confirmLabel={t("delete")}
        onCancel={() => setDeleting(null)}
        onConfirm={async () => {
          const target = deleting;
          setDeleting(null);
          if (target) await run(() => authFetch((token) => api.wiki.deleteVersion(token, blogSlug, target)), t("deleted"));
        }}
      />
    </section>
  );
}
