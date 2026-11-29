"use client";

import { useTranslations } from "next-intl";

import { SecretSettingsForm, SettingsCard, SourceBadge, useSettingsView } from "@/components/admin/SecretSettingsForm";
import { Alert } from "@/components/ui/Alert";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { SsoProviderName } from "@/lib/types";

const PROVIDER_LABELS: Record<SsoProviderName, string> = {
  google: "Google",
  microsoft: "Microsoft",
  github: "GitHub",
  linkedin: "LinkedIn",
};

/** The API does not expose the redirect base URL: it is set only in the environment. */
const redirectUrl = (provider: SsoProviderName) => `<NOCT_OAUTH_REDIRECT_BASE_URL>/api/v1/auth/sso/${provider}/callback`;

function SsoSettingsForm() {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminIntegrations");
  const { view, setView, loadError, reload, scheduleReread } = useSettingsView((token) => api.admin.getSsoSettings(token));

  return (
    <SettingsCard title={t("sso.title")} note={t("sso.note")} module="auth_sso" flags={view} loadError={loadError}>
      <Alert kind="info">{t("sso.privacy")}</Alert>
      {view?.providers.map((p) => (
        <section key={p.provider} aria-labelledby={`sso-${p.provider}`} className="flex flex-col gap-3 rounded-lg border border-border p-3">
          <div className="flex flex-wrap items-center gap-2">
            <h3 id={`sso-${p.provider}`} className="text-sm font-semibold text-foreground">
              {PROVIDER_LABELS[p.provider]}
            </h3>
            <SourceBadge source={p.source} />
          </div>
          <p className="text-[13px] text-muted">
            {t("sso.redirect")} <code className="break-all font-mono text-xs">{redirectUrl(p.provider)}</code>
          </p>
          <SecretSettingsForm
            state={p}
            canSave={view.can_save}
            section={`sso_${p.provider}`}
            fields={[{ name: "client_id", label: t("sso.clientId"), maxLength: 512, required: true }]}
            values={{ client_id: p.client_id ?? "" }}
            secret={{ name: "client_secret", label: t("sso.secret"), identity: t("sso.identity") }}
            saveLabel={t("sso.saveLabel", { provider: PROVIDER_LABELS[p.provider] })}
            confirmText={p.provider}
            onSave={async (values, secret) => {
              const payload = { client_id: values.client_id.trim(), ...secret };
              setView(await authFetch((token) => api.admin.saveSsoSettings(token, p.provider, payload)));
              scheduleReread();
            }}
            onRemove={async () => {
              await authFetch((token) => api.admin.deleteSsoSettings(token, p.provider));
              await reload();
              scheduleReread();
            }}
          />
        </section>
      ))}
    </SettingsCard>
  );
}

/** OAuth credentials of the SSO providers. Renders nothing unless the user is a super admin. */
export function AdminSsoCard() {
  const { user } = useAuth();
  if (user?.platform_role !== "super_admin") return null;
  return <SsoSettingsForm />;
}
