"use client";

import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { CardTitle } from "@/components/ui/Card";
import { Toggle } from "@/components/ui/Controls";
import { api, ApiClientError } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { FederationSpaceSharing } from "@/lib/types";

/** Federation sharing of a space, for its owner. Renders nothing until the state is known, and nothing at all when
 * the API answers 404 (module disabled) or 403 (not the owner). The toggle saves immediately. */
export function FederationSharing({ blogSlug }: { blogSlug: string }) {
  const t = useTranslations("FederationSharing");
  const { authFetch } = useAuth();
  const [sharing, setSharing] = useState<FederationSpaceSharing | null>(null);
  const [error, setError] = useState<"error" | "notShareable" | null>(null);
  const [hidden, setHidden] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    authFetch((token) => api.federation.spaceSharing(token, blogSlug))
      .then((value) => active && setSharing(value))
      .catch((err) => {
        if (!active) return;
        if (err instanceof ApiClientError && (err.status === 404 || err.status === 403)) setHidden(true);
        else setError("error");
      });
    return () => {
      active = false;
    };
  }, [authFetch, blogSlug]);

  async function change(shared: boolean) {
    setBusy(true);
    setError(null);
    try {
      setSharing(await authFetch((token) => api.federation.updateSpaceSharing(token, blogSlug, shared)));
    } catch (err) {
      if (err instanceof ApiClientError && err.code === "space_not_shareable") {
        setError("notShareable");
        // Read the state again to show the current reason.
        await authFetch((token) => api.federation.spaceSharing(token, blogSlug))
          .then(setSharing)
          .catch(() => undefined);
      } else {
        setError("error");
      }
    } finally {
      setBusy(false);
    }
  }

  if (hidden || (!sharing && !error)) return null;

  return (
    <section id="settings-federation" className="flex scroll-mt-6 flex-col gap-3">
      <CardTitle>{t("title")}</CardTitle>
      {error && <Alert kind="error">{t(error)}</Alert>}
      {sharing && (
        <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface px-4 py-3">
          <Toggle checked={sharing.shared} onChange={(v) => void change(v)} label={t("toggle")} disabled={busy} />
          <span className="text-[13px] text-muted">{t("note")}</span>
          <p role="status" className="text-[13px] text-foreground">
            {sharing.effective ? t("effective") : t("inactive")}
            {!sharing.effective && sharing.reason && t.has(`reasons.${sharing.reason}`) && ` ${t(`reasons.${sharing.reason}`)}`}
          </p>
        </div>
      )}
    </section>
  );
}
