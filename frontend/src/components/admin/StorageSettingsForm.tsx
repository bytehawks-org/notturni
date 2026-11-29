"use client";

import { useTranslations } from "next-intl";
import { type FormEvent, useEffect, useId, useRef, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { FieldHelp, Input, Label } from "@/components/ui/Field";
import { Pill } from "@/components/ui/Pill";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { AdminStorageSettings, StorageSettingsPayload, StorageTestResult, StorageWarning } from "@/lib/types";

/** The settings are applied by API and worker within a few seconds: read them again after this delay. */
export const STORAGE_REREAD_DELAY_MS = 3000;

/** The text the user types to confirm a save or a reset. */
const CONFIRM_TEXT = "storage";

type TextField = "endpoint_url" | "public_url" | "region" | "access_key_id" | "bucket_avatars" | "bucket_content" | "bucket_audit";
type Draft = Record<TextField | "secret", string>;

function draftOf(view: AdminStorageSettings): Draft {
  return {
    endpoint_url: view.endpoint_url ?? "",
    // The local storage URL is not a valid S3 public URL.
    public_url: view.backend === "s3" ? (view.public_url ?? "") : "",
    region: view.region ?? "",
    access_key_id: view.access_key_id ?? "",
    bucket_avatars: view.bucket_avatars ?? "",
    bucket_content: view.bucket_content ?? "",
    bucket_audit: view.bucket_audit ?? "",
    secret: "",
  };
}

function payloadOf(d: Draft): StorageSettingsPayload {
  const payload: StorageSettingsPayload = {
    endpoint_url: d.endpoint_url.trim() || null,
    public_url: d.public_url.trim() || null,
    region: d.region.trim() || null,
    access_key_id: d.access_key_id.trim(),
    bucket_avatars: d.bucket_avatars.trim(),
    bucket_content: d.bucket_content.trim(),
    bucket_audit: d.bucket_audit.trim(),
  };
  // An absent secret keeps the saved one.
  if (d.secret) payload.secret_access_key = d.secret;
  return payload;
}

function StorageSettingsForm() {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminStorage");
  const tc = useTranslations("Common");
  const notify = useToast();
  const id = useId();
  const [view, setView] = useState<AdminStorageSettings | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [error, setError] = useState<{ message: string; conflict: boolean } | null>(null);
  const [result, setResult] = useState<StorageTestResult | null>(null);
  // Kept apart from `view`: only a save or a test returns warnings, a later read would erase them.
  const [warnings, setWarnings] = useState<StorageWarning[]>([]);
  const [busy, setBusy] = useState<"save" | "test" | "remove" | null>(null);
  const [confirming, setConfirming] = useState<"save" | "remove" | null>(null);
  const formRef = useRef<HTMLFormElement>(null);
  const edited = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  // The latest `authFetch`: it changes when the access token is refreshed.
  const fetchRef = useRef(authFetch);
  useEffect(() => {
    fetchRef.current = authFetch;
  });

  const failure = (err: unknown) =>
    err instanceof ApiClientError
      ? { message: err.message, conflict: err.status === 409 }
      : { message: tc("unexpectedError"), conflict: false };

  /** Shows `next`; the draft is replaced unless the user has pending edits. */
  function show(next: AdminStorageSettings) {
    setView(next);
    if (!edited.current) setDraft(draftOf(next));
  }

  async function reload() {
    try {
      show(await fetchRef.current((token) => api.admin.getStorageSettings(token)));
    } catch (err) {
      setError(failure(err));
    }
  }

  useEffect(() => {
    // Mount only: a token refresh must not overwrite what the user is typing.
    void reload();
    return () => clearTimeout(timer.current);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function scheduleReread() {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => void reload(), STORAGE_REREAD_DELAY_MS);
  }

  if (!view || !draft) {
    return (
      <Card className="flex flex-col gap-4">
        <CardTitle>{t("title")}</CardTitle>
        {error ? <Alert kind="error">{error.message}</Alert> : <SkeletonRows rows={3} />}
      </Card>
    );
  }

  const patch = (changes: Partial<Draft>) => {
    edited.current = true;
    setResult(null);
    setWarnings([]);
    setDraft((d) => (d ? { ...d, ...changes } : d));
  };

  async function run(action: "save" | "test" | "remove", task: () => Promise<void>) {
    setBusy(action);
    setError(null);
    setResult(null);
    setWarnings([]);
    try {
      await task();
    } catch (err) {
      setError(failure(err));
    } finally {
      setBusy(null);
    }
  }

  function askSave(e: FormEvent) {
    e.preventDefault();
    setConfirming("save");
  }

  function save() {
    if (!draft) return;
    void run("save", async () => {
      const saved = await fetchRef.current((token) => api.admin.saveStorageSettings(token, payloadOf(draft)));
      edited.current = false;
      show(saved);
      setWarnings(saved.warnings);
      notify(t("saved"));
      scheduleReread();
    });
  }

  function test() {
    if (!draft) return;
    // Unchanged form: test the saved settings. Otherwise test what the form shows.
    if (edited.current && !formRef.current?.reportValidity()) return;
    const body = edited.current ? payloadOf(draft) : {};
    void run("test", async () => {
      const outcome = await fetchRef.current((token) => api.admin.testStorageSettings(token, body));
      setResult(outcome);
      setWarnings(outcome.warnings);
    });
  }

  function remove() {
    void run("remove", async () => {
      await fetchRef.current((token) => api.admin.deleteStorageSettings(token));
      edited.current = false;
      notify(t("resetToast"));
      await reload();
      scheduleReread();
    });
  }

  function confirm() {
    const action = confirming;
    setConfirming(null);
    if (action === "save") save();
    else if (action === "remove") remove();
  }

  const secretHelp = !view.secret_set ? t("secretUnset") : view.source === "env" ? t("secretEnv") : t("secretSet");

  const field = (name: TextField, label: string, maxLength: number, required: boolean, help?: string) => (
    <div className="flex flex-col">
      <Label htmlFor={`${id}-${name}`}>{label}</Label>
      <Input
        id={`${id}-${name}`}
        type={name.endsWith("_url") ? "url" : "text"}
        autoComplete="off"
        required={required}
        maxLength={maxLength}
        value={draft[name]}
        onChange={(e) => patch({ [name]: e.target.value })}
        aria-describedby={help ? `${id}-${name}-help` : undefined}
      />
      {help && <FieldHelp id={`${id}-${name}-help`}>{help}</FieldHelp>}
    </div>
  );

  return (
    <Card className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <div className="flex flex-wrap items-center gap-2">
          <CardTitle>{t("title")}</CardTitle>
          <Pill tone={view.source === "web" ? "primary" : "info"}>{t(`source.${view.source}`)}</Pill>
        </div>
        <p className="text-[13px] text-muted">{t("note")}</p>
      </div>
      <Alert kind="info">
        {t("publicRead")} {t("noMigration")}
      </Alert>
      {view.backend === "localstorage" && <Alert>{t("localBackend")}</Alert>}
      {view.objects_present && <Alert>{t("objectsPresent")}</Alert>}
      {!view.applied && <Alert>{t("notApplied")}</Alert>}
      {view.problem && <Alert kind="error">{t(`problems.${view.problem}`)}</Alert>}
      {!view.can_save && <Alert>{t("noKey")}</Alert>}

      <form ref={formRef} onSubmit={askSave} className="flex flex-col gap-4">
        {field("endpoint_url", t("endpoint"), 2048, false, t("endpointHelp"))}
        {field("public_url", t("publicUrl"), 2048, false, t("publicUrlHelp"))}
        {field("region", t("region"), 64, false)}
        <div className="grid gap-4 sm:grid-cols-2">
          {field("access_key_id", t("accessKeyId"), 128, true)}
          <div className="flex flex-col">
            <Label htmlFor={`${id}-secret`}>{t("secret")}</Label>
            <Input
              id={`${id}-secret`}
              type="password"
              autoComplete="new-password"
              maxLength={1024}
              value={draft.secret}
              onChange={(e) => patch({ secret: e.target.value })}
              aria-describedby={`${id}-secret-help`}
            />
            <FieldHelp id={`${id}-secret-help`}>{secretHelp}</FieldHelp>
          </div>
        </div>
        <div className="grid gap-4 sm:grid-cols-3">
          {field("bucket_avatars", t("bucketAvatars"), 63, true)}
          {field("bucket_content", t("bucketContent"), 63, true)}
          {field("bucket_audit", t("bucketAudit"), 63, true)}
        </div>

        {error?.conflict && <Alert kind="error">{t("conflict")}</Alert>}
        {error && <Alert kind="error">{error.message}</Alert>}
        {result && (
          <Alert kind={result.ok ? "success" : "error"}>
            {result.ok ? t("testOk") : t(`testErrors.${result.error ?? "other"}`)}
            {result.bucket && ` ${t("failedBucket", { bucket: result.bucket })}`}
          </Alert>
        )}
        {warnings.map((w) => (
          <Alert key={`${w.code}-${w.bucket}`}>{t(`warnings.${w.code}`, { bucket: w.bucket })}</Alert>
        ))}

        <div className="flex flex-wrap items-center gap-2">
          <Button type="submit" disabled={!view.can_save || busy !== null}>
            {busy === "save" ? tc("saving") : t("save")}
          </Button>
          <Button type="button" variant="secondary" disabled={busy !== null} onClick={test}>
            {busy === "test" ? t("testing") : t("test")}
          </Button>
          {view.source === "web" && (
            <Button type="button" variant="ghost" disabled={busy !== null} onClick={() => setConfirming("remove")}>
              {t("resetLabel")}
            </Button>
          )}
        </div>
        <p className="text-[13px] text-muted">{t("testHelp")}</p>
      </form>

      {/* Mounted only while open, so the typed confirmation starts empty every time. */}
      {confirming && (
        <ConfirmDialog
          open
          title={confirming === "save" ? t("saveTitle") : t("resetTitle")}
          body={t(confirming === "save" ? "saveBody" : "resetBody", { text: CONFIRM_TEXT })}
          confirmText={CONFIRM_TEXT}
          confirmLabel={confirming === "save" ? t("save") : t("resetLabel")}
          onCancel={() => setConfirming(null)}
          onConfirm={confirm}
        />
      )}
    </Card>
  );
}

/** Global file storage of the site. Renders nothing unless the user is a super admin. */
export function AdminStorageCard() {
  const { user } = useAuth();
  if (user?.platform_role !== "super_admin") return null;
  return <StorageSettingsForm />;
}
