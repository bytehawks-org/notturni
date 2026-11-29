"use client";

import { useTranslations } from "next-intl";
import { type FormEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle, SectionLabel } from "@/components/ui/Card";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { SegmentedControl } from "@/components/ui/Controls";
import { FieldHelp, Input, Label } from "@/components/ui/Field";
import { Pill } from "@/components/ui/Pill";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { AdminSmtpSettings, SmtpSecurity, SmtpSettingsPayload, SmtpSettingsView, SmtpTestResult } from "@/lib/types";

/** The settings are applied by API and worker within a few seconds: read them again after this delay. */
export const SMTP_REREAD_DELAY_MS = 3000;

export interface SmtpSettingsClient<V extends SmtpSettingsView> {
  load: () => Promise<V>;
  save: (payload: SmtpSettingsPayload) => Promise<V>;
  /** `{}` tests the saved settings. */
  test: (payload: SmtpSettingsPayload | Record<string, never>) => Promise<SmtpTestResult>;
  remove: () => Promise<void>;
}

export interface SmtpSettingsFormProps<V extends SmtpSettingsView> {
  /** Read once on mount for loading. Give the form a `key` if the target (for example the blog) changes. */
  client: SmtpSettingsClient<V>;
  title: string;
  description?: ReactNode;
  /** Status shown next to the title. */
  badge?: (view: V) => ReactNode;
  /** True when there are saved settings that can be deleted. */
  canRemove: (view: V) => boolean;
  /** `body` must tell the user to type `confirmText` (the saved host, or "smtp"). */
  removeText: {
    label: string;
    title: string;
    body: (confirmText: string) => string;
    done: string;
  };
  /** The password in `view` comes from the environment and is never copied into saved settings. */
  passwordFromEnv?: (view: V) => boolean;
  securityOptions?: SmtpSecurity[];
  /** False disables save and test; delete stays available. */
  allowed?: boolean;
}

interface Draft {
  host: string;
  port: string;
  security: SmtpSecurity;
  user: string;
  from: string;
  password: string;
  clearPassword: boolean;
}

const ALL_SECURITY: SmtpSecurity[] = ["none", "starttls", "tls"];

function draftOf(view: SmtpSettingsView, options: SmtpSecurity[]): Draft {
  return {
    host: view.host ?? "",
    port: String(view.port ?? 587),
    // A saved value that is no longer offered falls back to the default.
    security:
      view.security && options.includes(view.security) ? view.security : options.includes("starttls") ? "starttls" : options[0],
    user: view.user ?? "",
    from: view.from ?? "",
    password: "",
    clearPassword: false,
  };
}

function payloadOf(d: Draft): SmtpSettingsPayload {
  const payload: SmtpSettingsPayload = {
    host: d.host.trim(),
    port: Number(d.port),
    security: d.security,
    user: d.user.trim() || null,
    from: d.from.trim(),
  };
  // An absent password keeps the saved one.
  if (d.clearPassword) payload.password = null;
  else if (d.password) payload.password = d.password;
  return payload;
}

/** SMTP settings form: load, save, test and delete. The password lives only in component state. */
export function SmtpSettingsForm<V extends SmtpSettingsView>({
  client,
  title,
  description,
  badge,
  canRemove,
  removeText,
  passwordFromEnv,
  securityOptions = ALL_SECURITY,
  allowed = true,
}: SmtpSettingsFormProps<V>) {
  const t = useTranslations("SmtpSettings");
  const tc = useTranslations("Common");
  const notify = useToast();
  const id = useId();
  const [view, setView] = useState<V | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<SmtpTestResult | null>(null);
  const [busy, setBusy] = useState<"save" | "test" | "remove" | null>(null);
  const [confirming, setConfirming] = useState(false);
  const formRef = useRef<HTMLFormElement>(null);
  const edited = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  // The latest client: its callbacks change when the access token is refreshed.
  const clientRef = useRef(client);
  useEffect(() => {
    clientRef.current = client;
  });

  const message = (err: unknown) => (err instanceof ApiClientError ? err.message : tc("unexpectedError"));

  /** Shows `next`; the draft is replaced unless the user has pending edits. */
  function show(next: V) {
    setView(next);
    if (!edited.current) setDraft(draftOf(next, securityOptions));
  }

  async function reload() {
    try {
      show(await clientRef.current.load());
    } catch (err) {
      setError(message(err));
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
    timer.current = setTimeout(() => void reload(), SMTP_REREAD_DELAY_MS);
  }

  if (!view || !draft) {
    return (
      <Card className="flex flex-col gap-4">
        <CardTitle>{title}</CardTitle>
        {error ? <Alert kind="error">{error}</Alert> : <SkeletonRows rows={3} />}
      </Card>
    );
  }

  const patch = (changes: Partial<Draft>) => {
    edited.current = true;
    setResult(null);
    setDraft((d) => (d ? { ...d, ...changes } : d));
  };

  async function run(action: "save" | "test" | "remove", task: () => Promise<void>) {
    setBusy(action);
    setError(null);
    setResult(null);
    try {
      await task();
    } catch (err) {
      setError(message(err));
    } finally {
      setBusy(null);
    }
  }

  function save(e: FormEvent) {
    e.preventDefault();
    if (!draft) return;
    void run("save", async () => {
      const saved = await clientRef.current.save(payloadOf(draft));
      edited.current = false;
      show(saved);
      notify(t("saved"));
      scheduleReread();
    });
  }

  function test() {
    if (!draft) return;
    // Unchanged form: test the saved settings. Otherwise test what the form shows.
    if (edited.current && !formRef.current?.reportValidity()) return;
    const body = edited.current ? payloadOf(draft) : {};
    void run("test", async () => setResult(await clientRef.current.test(body)));
  }

  function remove() {
    setConfirming(false);
    void run("remove", async () => {
      await clientRef.current.remove();
      edited.current = false;
      notify(removeText.done);
      await reload();
      scheduleReread();
    });
  }

  const confirmText = view.host ?? "smtp";
  const passwordHelp = !view.password_set ? t("passwordUnset") : passwordFromEnv?.(view) ? t("passwordEnv") : t("passwordSet");

  return (
    <Card className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <div className="flex flex-wrap items-center gap-2">
          <CardTitle>{title}</CardTitle>
          {badge?.(view)}
        </div>
        {description && <p className="text-[13px] text-muted">{description}</p>}
      </div>
      {view.problem && <Alert kind="error">{t(`problems.${view.problem}`)}</Alert>}
      {/* `can_save` is also false when the feature is not allowed: only report the key when it is allowed. */}
      {allowed && !view.can_save && <Alert>{t("noKey")}</Alert>}

      <form ref={formRef} onSubmit={save} className="flex flex-col gap-4">
        <div className="grid gap-4 sm:grid-cols-[1fr_8rem]">
          <div className="flex flex-col">
            <Label htmlFor={`${id}-host`}>{t("host")}</Label>
            <Input id={`${id}-host`} required maxLength={253} value={draft.host} onChange={(e) => patch({ host: e.target.value })} />
          </div>
          <div className="flex flex-col">
            <Label htmlFor={`${id}-port`}>{t("port")}</Label>
            <Input id={`${id}-port`} type="number" required min={1} max={65535} value={draft.port} onChange={(e) => patch({ port: e.target.value })} />
          </div>
        </div>
        <div className="flex flex-col gap-1.5">
          <SectionLabel>{t("security")}</SectionLabel>
          <div className="max-w-sm">
            <SegmentedControl
              value={draft.security}
              options={securityOptions.map((value) => ({ value, label: t(`securityOptions.${value}`) }))}
              onChange={(security) => patch({ security })}
            />
          </div>
        </div>
        {draft.security === "none" && <Alert kind="error">{t("insecure")}</Alert>}
        <div className="flex flex-col">
          <Label htmlFor={`${id}-from`}>{t("from")}</Label>
          <Input id={`${id}-from`} required maxLength={320} value={draft.from} onChange={(e) => patch({ from: e.target.value })} aria-describedby={`${id}-from-help`} />
          <FieldHelp id={`${id}-from-help`}>{t("fromHelp")}</FieldHelp>
        </div>
        <div className="grid gap-4 sm:grid-cols-2">
          <div className="flex flex-col">
            <Label htmlFor={`${id}-user`}>{t("user")}</Label>
            <Input id={`${id}-user`} autoComplete="off" maxLength={320} value={draft.user} onChange={(e) => patch({ user: e.target.value })} aria-describedby={`${id}-user-help`} />
            <FieldHelp id={`${id}-user-help`}>{t("userHelp")}</FieldHelp>
          </div>
          <div className="flex flex-col">
            <Label htmlFor={`${id}-password`}>{t("password")}</Label>
            <Input
              id={`${id}-password`}
              type="password"
              autoComplete="new-password"
              maxLength={1024}
              disabled={draft.clearPassword}
              value={draft.password}
              onChange={(e) => patch({ password: e.target.value })}
              aria-describedby={`${id}-password-help`}
            />
            <FieldHelp id={`${id}-password-help`}>{passwordHelp}</FieldHelp>
            {view.password_set && (
              <label className="mt-1.5 flex items-center gap-2 text-[13px] text-muted">
                <input type="checkbox" checked={draft.clearPassword} onChange={(e) => patch({ clearPassword: e.target.checked, password: "" })} />
                {t("clearPassword")}
              </label>
            )}
          </div>
        </div>

        {error && <Alert kind="error">{error}</Alert>}
        {result && <Alert kind={result.ok ? "success" : "error"}>{result.ok ? t("testOk") : t(`testErrors.${result.error ?? "other"}`)}</Alert>}

        <div className="flex flex-wrap items-center gap-2">
          <Button type="submit" disabled={!allowed || !view.can_save || busy !== null}>
            {busy === "save" ? tc("saving") : t("save")}
          </Button>
          <Button type="button" variant="secondary" disabled={!allowed || busy !== null} onClick={test}>
            {busy === "test" ? t("testing") : t("test")}
          </Button>
          {canRemove(view) && (
            <Button type="button" variant="ghost" disabled={busy !== null} onClick={() => setConfirming(true)}>
              {removeText.label}
            </Button>
          )}
        </div>
        <p className="text-[13px] text-muted">{t("testHelp")}</p>
      </form>

      {/* Mounted only while open, so the typed confirmation starts empty every time. */}
      {confirming && (
        <ConfirmDialog
          open
          title={removeText.title}
          body={removeText.body(confirmText)}
          confirmText={confirmText}
          confirmLabel={removeText.label}
          onCancel={() => setConfirming(false)}
          onConfirm={remove}
        />
      )}
    </Card>
  );
}

const SOURCE_TONE = { web: "primary", env: "info", none: "neutral" } as const;

/** Global SMTP of the site. Renders nothing unless the user is a super admin. */
export function AdminSmtpCard() {
  const { user, authFetch } = useAuth();
  const t = useTranslations("AdminSmtp");
  if (user?.platform_role !== "super_admin") return null;
  return (
    <SmtpSettingsForm<AdminSmtpSettings>
      client={{
        load: () => authFetch((token) => api.admin.getSmtpSettings(token)),
        save: (payload) => authFetch((token) => api.admin.saveSmtpSettings(token, payload)),
        test: (payload) => authFetch((token) => api.admin.testSmtpSettings(token, payload)),
        remove: () => authFetch((token) => api.admin.deleteSmtpSettings(token)),
      }}
      title={t("title")}
      description={t("note")}
      badge={(view) => <Pill tone={SOURCE_TONE[view.source]}>{t(`source.${view.source}`)}</Pill>}
      canRemove={(view) => view.source === "web"}
      passwordFromEnv={(view) => view.source === "env"}
      removeText={{
        label: t("resetLabel"),
        title: t("resetTitle"),
        body: (text) => t("resetBody", { text }),
        done: t("resetToast"),
      }}
    />
  );
}
