"use client";

import { useTranslations } from "next-intl";

import { SecretSettingsForm, SettingsCard, SourceBadge, useSettingsView } from "@/components/admin/SecretSettingsForm";
import { Alert } from "@/components/ui/Alert";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { BackupSettingsPayload } from "@/lib/types";

/** The text the user types to confirm a save or a reset. */
const CONFIRM_TEXT = "backup";

type Field = "bucket" | "endpoint_url" | "region" | "access_key_id";

function payloadOf(values: Record<Field, string>, secret: Record<string, string>): BackupSettingsPayload {
  return {
    bucket: values.bucket.trim(),
    endpoint_url: values.endpoint_url.trim() || null,
    region: values.region.trim() || null,
    access_key_id: values.access_key_id.trim(),
    ...secret,
  };
}

function BackupSettingsForm() {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminIntegrations");
  const { view, setView, loadError, reload, scheduleReread } = useSettingsView((token) => api.admin.getBackupSettings(token));

  return (
    <SettingsCard
      title={t("backup.title")}
      note={t("backup.note")}
      module="backup"
      flags={view}
      loadError={loadError}
      badge={view && <SourceBadge source={view.source} />}
    >
      {view && (
        <>
          {/* Text of the API. */}
          <Alert>{view.notice}</Alert>
          <SecretSettingsForm<Field>
            state={view}
            canSave={view.can_save}
            section="backup_s3"
            fields={[
              { name: "bucket", label: t("backup.bucket"), maxLength: 63, required: true, help: t("backup.bucketHelp") },
              { name: "endpoint_url", label: t("backup.endpoint"), maxLength: 2048, required: false, type: "url", help: t("backup.endpointHelp") },
              { name: "region", label: t("backup.region"), maxLength: 64, required: false },
              { name: "access_key_id", label: t("backup.accessKeyId"), maxLength: 128, required: true },
            ]}
            values={{
              bucket: view.bucket ?? "",
              endpoint_url: view.endpoint_url ?? "",
              region: view.region ?? "",
              access_key_id: view.access_key_id ?? "",
            }}
            secret={{ name: "secret_access_key", label: t("backup.secret"), identity: t("backup.identity") }}
            saveLabel={t("backup.saveLabel")}
            confirmSave={{ title: t("backup.saveTitle"), body: t("backup.saveBody", { text: CONFIRM_TEXT }) }}
            confirmText={CONFIRM_TEXT}
            onSave={async (values, secret) => {
              setView(await authFetch((token) => api.admin.saveBackupSettings(token, payloadOf(values, secret))));
              scheduleReread();
            }}
            onRemove={async () => {
              await authFetch((token) => api.admin.deleteBackupSettings(token));
              await reload();
              scheduleReread();
            }}
            test={{
              label: t("backup.test"),
              busyLabel: t("backup.testing"),
              help: t("backup.testHelp"),
              run: async (draft) => {
                const body = draft ? payloadOf(draft.values, draft.secret) : {};
                const outcome = await authFetch((token) => api.admin.testBackupSettings(token, body));
                return {
                  ok: outcome.ok,
                  message: outcome.ok ? t("backup.testOk") : t(`backup.testErrors.${outcome.error ?? "other"}`),
                };
              },
            }}
          />
        </>
      )}
    </SettingsCard>
  );
}

/** Destination of the database backups. Renders nothing unless the user is a super admin. */
export function AdminBackupCard() {
  const { user } = useAuth();
  if (user?.platform_role !== "super_admin") return null;
  return <BackupSettingsForm />;
}
