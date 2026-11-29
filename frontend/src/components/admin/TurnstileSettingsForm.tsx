"use client";

import { useTranslations } from "next-intl";

import { SecretSettingsForm, SettingsCard, SourceBadge, useSettingsView } from "@/components/admin/SecretSettingsForm";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";

function TurnstileSettingsForm() {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminIntegrations");
  const { view, setView, loadError, reload, scheduleReread } = useSettingsView((token) => api.admin.getTurnstileSettings(token));

  return (
    <SettingsCard
      title={t("turnstile.title")}
      note={t("turnstile.note")}
      module="comments"
      flags={view}
      loadError={loadError}
      badge={view && <SourceBadge source={view.source} />}
    >
      {view && (
        <SecretSettingsForm
          state={view}
          canSave={view.can_save}
          section="turnstile"
          fields={[{ name: "site_key", label: t("turnstile.siteKey"), maxLength: 128, required: true }]}
          values={{ site_key: view.site_key ?? "" }}
          secret={{ name: "secret_key", label: t("turnstile.secret"), identity: t("turnstile.identity") }}
          saveLabel={t("turnstile.saveLabel")}
          confirmText="turnstile"
          onSave={async (values, secret) => {
            const payload = { site_key: values.site_key.trim(), ...secret };
            setView(await authFetch((token) => api.admin.saveTurnstileSettings(token, payload)));
            scheduleReread();
          }}
          onRemove={async () => {
            await authFetch((token) => api.admin.deleteTurnstileSettings(token));
            await reload();
            scheduleReread();
          }}
        />
      )}
    </SettingsCard>
  );
}

/** Turnstile keys. Renders nothing unless the user is a super admin. */
export function AdminTurnstileCard() {
  const { user } = useAuth();
  if (user?.platform_role !== "super_admin") return null;
  return <TurnstileSettingsForm />;
}
