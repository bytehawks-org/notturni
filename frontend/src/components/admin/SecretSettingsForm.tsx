"use client";

import { useTranslations } from "next-intl";
import { type FormEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { FieldHelp, Input, Label } from "@/components/ui/Field";
import { Pill } from "@/components/ui/Pill";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { SecretSettingsState, SettingsSectionFlags } from "@/lib/types";

/** The settings are applied by API and worker within a few seconds: read them again after this delay. */
export const SETTINGS_REREAD_DELAY_MS = 3000;

/** Loads a settings view with the user token and reads it again after a change. */
export function useSettingsView<V>(load: (token: string) => Promise<V>) {
  const { authFetch } = useAuth();
  const tc = useTranslations("Common");
  const [view, setView] = useState<V | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  // The latest callbacks: `authFetch` changes when the access token is refreshed.
  const ref = useRef({ authFetch, load });
  useEffect(() => {
    ref.current = { authFetch, load };
  });

  async function reload() {
    try {
      setView(await ref.current.authFetch((token) => ref.current.load(token)));
      setLoadError(null);
    } catch (err) {
      setLoadError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
    }
  }

  useEffect(() => {
    void reload();
    return () => clearTimeout(timer.current);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function scheduleReread() {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => void reload(), SETTINGS_REREAD_DELAY_MS);
  }

  return { view, setView, loadError, reload, scheduleReread };
}

/** Card frame of a settings section: title, notes, loading state and the flags of the section. */
export function SettingsCard({
  title,
  note,
  module,
  flags,
  loadError,
  badge,
  children,
}: {
  title: string;
  note: string;
  module: string;
  flags: SettingsSectionFlags | null;
  loadError: string | null;
  badge?: ReactNode;
  children: ReactNode;
}) {
  const t = useTranslations("AdminIntegrations");
  return (
    <Card className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <div className="flex flex-wrap items-center gap-2">
          <CardTitle>{title}</CardTitle>
          {badge}
        </div>
        <p className="text-[13px] text-muted">{note}</p>
      </div>
      {loadError && <Alert kind="error">{loadError}</Alert>}
      {!flags && !loadError && <SkeletonRows rows={3} />}
      {flags && !flags.module_enabled && <Alert>{t("moduleDisabled", { module })}</Alert>}
      {flags && !flags.can_save && <Alert>{t("noKey")}</Alert>}
      {flags && children}
    </Card>
  );
}

export function SourceBadge({ source }: { source: SecretSettingsState["source"] }) {
  const t = useTranslations("AdminIntegrations");
  return <Pill tone={source === "web" ? "primary" : "info"}>{t(`source.${source}`)}</Pill>;
}

export interface SettingsField<K extends string> {
  name: K;
  label: string;
  maxLength: number;
  required: boolean;
  type?: "text" | "url";
  help?: string;
}

/**
 * Text fields plus one write-only secret. The secret field always starts empty, and an empty secret is
 * not sent, so the server keeps the saved one.
 */
export function SecretSettingsForm<K extends string>({
  state,
  canSave,
  section,
  fields,
  values,
  secret,
  saveLabel,
  confirmSave,
  confirmText,
  onSave,
  onRemove,
  test,
}: {
  state: SecretSettingsState;
  canSave: boolean;
  /** Section name of `noct-ctl settings reset`. */
  section: string;
  fields: SettingsField<K>[];
  /** Current values, shown until the user edits the form. */
  values: Record<K, string>;
  secret: { name: string; label: string; identity: string };
  saveLabel: string;
  /** When set, a save needs a typed confirmation. */
  confirmSave?: { title: string; body: string };
  /** The text the user types to confirm. */
  confirmText: string;
  onSave: (values: Record<K, string>, secret: Record<string, string>) => Promise<void>;
  onRemove: () => Promise<void>;
  test?: {
    label: string;
    busyLabel: string;
    help: string;
    /** `null`: the form is unchanged, test the settings in use. */
    run: (draft: { values: Record<K, string>; secret: Record<string, string> } | null) => Promise<{ ok: boolean; message: string }>;
  };
}) {
  const t = useTranslations("AdminIntegrations");
  const tc = useTranslations("Common");
  const notify = useToast();
  const id = useId();
  const formRef = useRef<HTMLFormElement>(null);
  // `null` until the user types: a later read then updates the form.
  const [edits, setEdits] = useState<{ values: Record<K, string>; secret: string } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<{ ok: boolean; message: string } | null>(null);
  const [busy, setBusy] = useState<"save" | "test" | "remove" | null>(null);
  const [confirming, setConfirming] = useState<"save" | "remove" | null>(null);
  const draft = edits ?? { values, secret: "" };
  const secretBody = (): Record<string, string> => (draft.secret ? { [secret.name]: draft.secret } : {});

  function patch(changes: Partial<{ values: Record<K, string>; secret: string }>) {
    setResult(null);
    setEdits({ ...draft, ...changes });
  }

  async function run(action: "save" | "test" | "remove", task: () => Promise<void>) {
    setBusy(action);
    setError(null);
    setResult(null);
    try {
      await task();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
    } finally {
      setBusy(null);
    }
  }

  function save() {
    void run("save", async () => {
      await onSave(draft.values, secretBody());
      setEdits(null);
      notify(t("saved"));
    });
  }

  function submit(e: FormEvent) {
    e.preventDefault();
    if (confirmSave) setConfirming("save");
    else save();
  }

  function runTest() {
    if (!test) return;
    if (edits && !formRef.current?.reportValidity()) return;
    const body = edits ? { values: draft.values, secret: secretBody() } : null;
    void run("test", async () => setResult(await test.run(body)));
  }

  function confirm() {
    const action = confirming;
    setConfirming(null);
    if (action === "save") save();
    else if (action === "remove") {
      void run("remove", async () => {
        await onRemove();
        setEdits(null);
        notify(t("resetToast"));
      });
    }
  }

  const secretHelp = !state.secret_set
    ? t("secretUnset")
    : state.source === "env"
      ? t("secretEnv")
      : t("secretSet", { identity: secret.identity });

  return (
    <>
      {state.problem && <Alert kind="error">{t(`problems.${state.problem}`, { section })}</Alert>}
      <form ref={formRef} onSubmit={submit} className="flex flex-col gap-4">
        {fields.map((field) => (
          <div key={field.name} className="flex flex-col">
            <Label htmlFor={`${id}-${field.name}`}>{field.label}</Label>
            <Input
              id={`${id}-${field.name}`}
              type={field.type ?? "text"}
              autoComplete="off"
              required={field.required}
              maxLength={field.maxLength}
              value={draft.values[field.name]}
              onChange={(e) => patch({ values: { ...draft.values, [field.name]: e.target.value } })}
              aria-describedby={field.help ? `${id}-${field.name}-help` : undefined}
            />
            {field.help && <FieldHelp id={`${id}-${field.name}-help`}>{field.help}</FieldHelp>}
          </div>
        ))}
        <div className="flex flex-col">
          <Label htmlFor={`${id}-secret`}>{secret.label}</Label>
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

        {error && <Alert kind="error">{error}</Alert>}
        {result && <Alert kind={result.ok ? "success" : "error"}>{result.message}</Alert>}

        <div className="flex flex-wrap items-center gap-2">
          <Button type="submit" disabled={!canSave || busy !== null}>
            {busy === "save" ? tc("saving") : saveLabel}
          </Button>
          {test && (
            <Button type="button" variant="secondary" disabled={busy !== null} onClick={runTest}>
              {busy === "test" ? test.busyLabel : test.label}
            </Button>
          )}
          {state.source === "web" && (
            <Button type="button" variant="ghost" disabled={busy !== null} onClick={() => setConfirming("remove")}>
              {t("reset")}
            </Button>
          )}
        </div>
        {test && <p className="text-[13px] text-muted">{test.help}</p>}
      </form>

      {/* Mounted only while open, so the typed confirmation starts empty every time. */}
      {confirming && (
        <ConfirmDialog
          open
          title={confirming === "save" ? (confirmSave?.title ?? "") : t("resetTitle")}
          body={confirming === "save" ? (confirmSave?.body ?? "") : t("resetBody", { text: confirmText })}
          confirmText={confirmText}
          confirmLabel={confirming === "save" ? saveLabel : t("reset")}
          onCancel={() => setConfirming(null)}
          onConfirm={confirm}
        />
      )}
    </>
  );
}
