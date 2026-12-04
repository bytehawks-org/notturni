"use client";

import { useLocale, useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle, SectionLabel } from "@/components/ui/Card";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { Pill } from "@/components/ui/Pill";
import { SkeletonRows } from "@/components/ui/States";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { formatDateTime } from "@/lib/format";
import type { FederationKey } from "@/lib/types";

import { useFederationError } from "./errors";

function CopyValue({ label, value, copyLabel }: { label: string; value: string; copyLabel: string }) {
  const t = useTranslations("AdminFederation.keys");
  const tc = useTranslations("Common");
  const [result, setResult] = useState<"copied" | "failed" | null>(null);
  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setResult("copied");
    } catch {
      setResult("failed");
    }
  }
  return (
    <div className="flex flex-col gap-1">
      <SectionLabel>{label}</SectionLabel>
      <div className="flex flex-wrap items-center gap-2">
        <code className="min-w-0 break-all font-mono text-xs text-foreground">{value}</code>
        <Button variant="secondary" size="sm" aria-label={copyLabel} onClick={() => void copy()}>
          {result === "copied" ? tc("copied") : tc("copy")}
        </Button>
      </div>
      {result === "failed" && <p className="text-xs text-danger">{t("copyFailed")}</p>}
    </div>
  );
}

/** One key: its state and what to publish in DNS. Only active and retiring keys can be compromised. */
function KeyItem({ k, busy, onCompromise }: { k: FederationKey; busy: boolean; onCompromise: (k: FederationKey) => void }) {
  const t = useTranslations("AdminFederation.keys");
  const locale = useLocale();
  const tone = k.state === "active" ? "ok" : k.state === "compromised" ? "danger" : k.state === "pending" ? "info" : "neutral";
  return (
    <div className="flex flex-col gap-2 border-t border-border pt-3">
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <span className="text-muted">{t("state")}</span>
        <Pill tone={tone}>{t.has(`states.${k.state}`) ? t(`states.${k.state}`) : k.state}</Pill>
      </div>
      {!k.usable && <p className="text-sm text-warn">{t("unusable")}</p>}
      {k.state === "pending" && <p className="text-sm text-muted">{t("pendingHint")}</p>}
      {k.state === "retiring" && k.not_after && (
        <p className="text-sm text-muted">{t("retiringUntil", { date: formatDateTime(k.not_after, locale) })}</p>
      )}
      {k.state === "compromised" && <p className="text-sm text-muted">{t("compromisedNote")}</p>}
      {(k.state === "pending" || k.state === "active" || k.state === "retiring") && (
        <CopyValue label={t("name")} value={k.dns_name} copyLabel={t("copyName")} />
      )}
      {(k.state === "pending" || k.state === "active") && (
        <CopyValue label={t("value")} value={k.txt_value} copyLabel={t("copyValue")} />
      )}
      {(k.state === "active" || k.state === "retiring") && (
        <div>
          <Button variant="danger" size="sm" disabled={busy} onClick={() => onCompromise(k)}>
            {t("compromise.button")}
          </Button>
        </div>
      )}
    </div>
  );
}

export function KeysCard() {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminFederation.keys");
  const tErr = useTranslations("AdminFederation.errors");
  const errorText = useFederationError();
  const [keys, setKeys] = useState<FederationKey[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [compromising, setCompromising] = useState<FederationKey | null>(null);
  const [compromised, setCompromised] = useState(false);

  /** A 409 without a known code means the server has no usable secrets key. */
  const failure = useCallback(
    (err: unknown) =>
      err instanceof ApiClientError && err.status === 409 && (!err.code || !tErr.has(err.code))
        ? t("noSecretsKey")
        : errorText(err),
    [errorText, t, tErr]
  );

  const load = useCallback(
    () =>
      authFetch((token) => api.federation.keys(token))
        .then((list) => {
          setKeys(list);
          setLoadError(null);
        })
        .catch((err) => setLoadError(failure(err))),
    [authFetch, failure]
  );

  useEffect(() => {
    void load();
  }, [load]);

  /** Runs one key action and shows its result. Every key action answers with the key list. */
  async function act(change: (token: string) => Promise<FederationKey[]>, done?: string): Promise<boolean> {
    setBusy(true);
    setActionError(null);
    setNotice(null);
    try {
      setKeys(await authFetch(change));
      if (done) setNotice(done);
      return true;
    } catch (err) {
      setActionError(failure(err));
      return false;
    } finally {
      setBusy(false);
    }
  }

  function rotate() {
    void act(
      (token) => api.federation.rotateKey(token).then(() => api.federation.keys(token)),
      t("rotated")
    );
  }

  function activate() {
    void act((token) => api.federation.activateKey(token), t("activated"));
  }

  function confirmCompromise() {
    const key = compromising;
    if (!key) return;
    setCompromising(null);
    setCompromised(false);
    void act((token) => api.federation.compromiseKey(token, key.kid), undefined).then((ok) => setCompromised(ok));
  }

  const pending = keys?.find((k) => k.state === "pending");
  // The key to publish after a compromise: the active key, else the pending one.
  const replacement = keys?.find((k) => k.state === "active") ?? pending;

  return (
    <Card className="flex flex-col gap-4">
      <CardTitle>{t("title")}</CardTitle>
      {loadError ? (
        <Alert kind="error">{loadError}</Alert>
      ) : keys === null ? (
        <SkeletonRows rows={2} />
      ) : (
        <>
          <p className="text-sm text-muted">{t("publish")}</p>
          {keys.length === 0 && <p className="text-sm text-muted">{t("empty")}</p>}
          {keys.map((k) => (
            <KeyItem key={k.kid} k={k} busy={busy} onCompromise={setCompromising} />
          ))}
          {actionError && <Alert kind="error">{actionError}</Alert>}
          {notice && (
            <p role="status" className="text-sm text-primary">
              {notice}
            </p>
          )}
          <div className="flex flex-wrap gap-2 border-t border-border pt-3">
            {/* A pending key that cannot be opened is replaced by a new rotation. */}
            {(!pending || !pending.usable) && (
              <Button variant="primary" size="sm" disabled={busy} onClick={rotate}>
                {t("rotate")}
              </Button>
            )}
            {pending?.usable && (
              <Button variant="primary" size="sm" disabled={busy} onClick={activate}>
                {t("activate")}
              </Button>
            )}
          </div>
          {compromised && (
            <div role="status" className="flex flex-col gap-3 rounded-md border border-border p-3 text-sm">
              <p className="font-semibold text-foreground">{t("compromise.stepsTitle")}</p>
              <ol className="list-decimal pl-5 text-muted">
                <li>{t("compromise.step1")}</li>
                <li>{t("compromise.step2")}</li>
                <li>{t("compromise.step3")}</li>
              </ol>
              {replacement ? (
                <>
                  <CopyValue label={t("name")} value={replacement.dns_name} copyLabel={t("copyName")} />
                  <CopyValue label={t("value")} value={replacement.txt_value} copyLabel={t("copyValue")} />
                </>
              ) : (
                <p className="text-muted">{t("compromise.noReplacement")}</p>
              )}
            </div>
          )}
        </>
      )}
      {/* Mounted per key, so the typed text never carries over to another key. */}
      {compromising && (
        <ConfirmDialog
          open
          title={t("compromise.title", { kid: compromising.kid })}
          body={t("compromise.body")}
          confirmText={compromising.kid}
          confirmLabel={t("compromise.confirm")}
          onCancel={() => setCompromising(null)}
          onConfirm={confirmCompromise}
        />
      )}
    </Card>
  );
}
