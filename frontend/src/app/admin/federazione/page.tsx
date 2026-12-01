"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { BlocksSection, NoticesSection } from "@/components/admin/federation/BlocksSection";
import { DirectoryCard } from "@/components/admin/federation/DirectoryCard";
import { useFederationError } from "@/components/admin/federation/errors";
import { KeysCard } from "@/components/admin/federation/KeysCard";
import { LinksSection } from "@/components/admin/federation/LinksSection";
import { NewLinkForm } from "@/components/admin/federation/NewLinkForm";
import { SettingsCard } from "@/components/admin/federation/SettingsCard";
import { SharingHint } from "@/components/admin/federation/SharingHint";
import { Alert } from "@/components/ui/Alert";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { FederationBlock, FederationLink, FederationNotice, FederationSettings } from "@/lib/types";

interface Data {
  settings: FederationSettings;
  links: FederationLink[];
  blocks: FederationBlock[];
  notices: FederationNotice[];
}

/** Federation administration, super admin only. The step-up dialog of the layout opens when the API asks for it. */
export default function AdminFederationPage() {
  const { user } = useAuth();
  const t = useTranslations("AdminFederation");
  if (!user) return null;
  if (user.platform_role !== "super_admin") return <Alert kind="error">{t("superAdminOnly")}</Alert>;
  return <FederationAdmin />;
}

function FederationAdmin() {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminFederation");
  const errorText = useFederationError();
  const notify = useToast();
  const [data, setData] = useState<Data | null>(null);
  const [disabled, setDisabled] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState<{ action: "revoke" | "delete"; link: FederationLink } | null>(null);
  // Set by the directory: pre-fills the link form. `nonce` remounts the form, so a repeated click works too.
  const [prefill, setPrefill] = useState<{ fqdn: string; nonce: number } | null>(null);

  const load = useCallback(
    () =>
      // The settings come first: they answer 404 while the module is disabled.
      authFetch((token) => api.federation.settings(token))
        .then(async (settings) => {
          const [links, blocks, notices] = await Promise.all([
            authFetch((token) => api.federation.links(token)),
            authFetch((token) => api.federation.blocks(token)),
            authFetch((token) => api.federation.notices(token)),
          ]);
          setData({ settings, links, blocks, notices });
          setLoadError(null);
        })
        .catch((err) => {
          if (err instanceof ApiClientError && err.status === 404) setDisabled(true);
          else setLoadError(errorText(err));
        }),
    [authFetch, errorText]
  );

  useEffect(() => {
    void load();
  }, [load]);

  /** Runs one change, then reloads: a change (also a refused one) can alter more than one list. */
  async function run(change: (token: string) => Promise<unknown>, success?: string): Promise<boolean> {
    setBusy(true);
    setError(null);
    let ok = false;
    try {
      await authFetch(change);
      ok = true;
      if (success) notify(success);
    } catch (err) {
      setError(errorText(err));
    }
    await load();
    setBusy(false);
    return ok;
  }

  function confirmed() {
    if (!confirm) return;
    const { action, link } = confirm;
    setConfirm(null);
    void run((token) =>
      action === "delete" ? api.federation.deleteLink(token, link.id) : api.federation.revokeLink(token, link.id)
    );
  }

  const confirmKey = confirm?.action === "delete" ? "delete" : confirm?.link.state === "pending_out" ? "cancel" : "revoke";

  return (
    <div className="flex max-w-3xl flex-col gap-6">
      <div>
        <h1 className="font-serif text-2xl text-foreground">{t("title")}</h1>
        <p className="mt-2 text-sm text-muted">{t("intro")}</p>
      </div>

      {disabled ? (
        <Alert kind="info">{t("disabled")}</Alert>
      ) : (
        <>
          {loadError && <Alert kind="error">{loadError}</Alert>}
          <KeysCard />
          {data === null ? (
            !loadError && <SkeletonRows rows={4} />
          ) : (
            <>
              {/* Kept next to the viewport: the failing action can be far down the page. */}
              {error && (
                <div role="alert" className="sticky top-2 z-10 rounded-md bg-surface">
                  <Alert kind="error">{error}</Alert>
                </div>
              )}
              <SettingsCard
                settings={data.settings}
                busy={busy}
                onSoloJoins={(accept) =>
                  void run((token) => api.federation.updateSettings(token, { accept_solo_joins: accept }), t("settings.saved"))
                }
              />
              {data.settings.kind === "platform" && (
                <DirectoryCard
                  links={data.links}
                  onRequestLink={(fqdn) => setPrefill({ fqdn, nonce: (prefill?.nonce ?? 0) + 1 })}
                />
              )}
              <NewLinkForm
                key={prefill?.nonce ?? 0}
                kind={data.settings.kind}
                busy={busy}
                prefillFqdn={prefill?.fqdn}
                onSubmit={(payload) => run((token) => api.federation.createLink(token, payload), t("create.sent"))}
              />
              {data.settings.kind === "solo" &&
                data.links.some((l) => ["active", "pending_in", "pending_out"].includes(l.state)) && <SharingHint />}
              <LinksSection
                kind={data.settings.kind}
                links={data.links}
                busy={busy}
                actions={{
                  accept: (link, mode) => void run((token) => api.federation.acceptLink(token, link.id, mode)),
                  reject: (link) => void run((token) => api.federation.rejectLink(token, link.id)),
                  revoke: (link) => setConfirm({ action: "revoke", link }),
                  remove: (link) => setConfirm({ action: "delete", link }),
                }}
              />
              <BlocksSection
                blocks={data.blocks}
                busy={busy}
                onBlock={(fqdn) => run((token) => api.federation.block(token, fqdn))}
                onUnblock={(fqdn) => void run((token) => api.federation.unblock(token, fqdn))}
              />
              <NoticesSection
                notices={data.notices}
                busy={busy}
                onConfirm={(id) => void run((token) => api.federation.confirmNotice(token, id))}
                onDismiss={(id) => void run((token) => api.federation.dismissNotice(token, id))}
              />
            </>
          )}
        </>
      )}

      {/* Mounted per request, so the typed text never carries over to another link. */}
      {confirm && (
        <ConfirmDialog
          open
          title={t(`confirm.${confirmKey}Title`, { fqdn: confirm.link.peer_fqdn })}
          body={t(`confirm.${confirmKey}Body`)}
          confirmText={confirm.link.peer_fqdn}
          confirmLabel={t(`links.${confirmKey}`)}
          onCancel={() => setConfirm(null)}
          onConfirm={confirmed}
        />
      )}
    </div>
  );
}
