"use client";

import { useTranslations } from "next-intl";
import { type FormEvent, useEffect, useId, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Input, Label } from "@/components/ui/Field";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { registerStepUpPrompt, type StepUpGrant } from "@/lib/step-up";

const ERROR_KEYS = {
  step_up_failed: "failed",
  step_up_no_password: "noPassword",
  step_up_factor_unavailable: "factorUnavailable",
} as const;

/** Password and MFA code are write-only: they live only while this dialog is mounted. */
function StepUpDialog({ onDone }: { onDone: (grant: StepUpGrant | null) => void }) {
  const { authFetch } = useAuth();
  const t = useTranslations("StepUp");
  const tc = useTranslations("Common");
  const id = useId();
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [method, setMethod] = useState<"totp" | "email" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function send(withCode: string) {
    setBusy(true);
    setError(null);
    try {
      const payload = withCode ? { password, code: withCode } : { password };
      const answer = await authFetch((token) => api.admin.stepUp(token, payload));
      setCode("");
      if ("step_up_token" in answer) {
        setPassword("");
        onDone(answer);
      } else {
        // The password stays in the field: the API needs it again together with the code.
        setMethod(answer.method);
      }
    } catch (err) {
      setPassword("");
      setCode("");
      if (!(err instanceof ApiClientError)) setError(tc("unexpectedError"));
      else if (err.status === 429) setError(t("rateLimited"));
      else {
        const key = ERROR_KEYS[err.code as keyof typeof ERROR_KEYS];
        setError(key ? t(key) : err.message);
      }
    } finally {
      setBusy(false);
    }
  }

  function submit(e: FormEvent) {
    e.preventDefault();
    if (!busy) void send(method ? code.trim() : "");
  }

  return (
    <div
      className="fixed inset-0 z-[60] grid place-items-center bg-[rgb(10_10_12/0.55)] p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby={`${id}-title`}
      onKeyDown={(e) => {
        if (e.key === "Escape") onDone(null);
      }}
    >
      <form onSubmit={submit} className="flex w-full max-w-md flex-col gap-3 rounded-xl border border-border bg-surface p-6 text-sm shadow-soft">
        <h2 id={`${id}-title`} className="font-serif text-xl">
          {t("title")}
        </h2>
        <p className="leading-relaxed text-muted">{t("body")}</p>
        <div className="flex flex-col">
          <Label htmlFor={`${id}-password`}>{t("password")}</Label>
          <Input
            id={`${id}-password`}
            type="password"
            autoComplete="current-password"
            required
            autoFocus
            maxLength={2048}
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
        </div>
        {method && (
          <>
            <Alert kind="info">{t(method === "email" ? "codeSent" : "codeTotp")}</Alert>
            <div className="flex flex-col">
              <Label htmlFor={`${id}-code`}>{t("code")}</Label>
              <Input
                id={`${id}-code`}
                autoComplete="one-time-code"
                inputMode="numeric"
                required
                autoFocus
                maxLength={16}
                value={code}
                onChange={(e) => setCode(e.target.value)}
              />
            </div>
          </>
        )}
        {error && <Alert kind="error">{error}</Alert>}
        <div className="mt-1.5 flex flex-wrap justify-end gap-2">
          {method === "email" && (
            <Button type="button" variant="ghost" size="sm" disabled={busy || !password} onClick={() => void send("")}>
              {t("resend")}
            </Button>
          )}
          <Button type="button" variant="secondary" size="sm" onClick={() => onDone(null)}>
            {tc("cancel")}
          </Button>
          <Button type="submit" size="sm" disabled={busy || !password || (method !== null && !code.trim())}>
            {tc("confirm")}
          </Button>
        </div>
      </form>
    </div>
  );
}

/** Shows the confirmation dialog when an API call asks for step-up. Mount it once per layout (admin and dashboard are never mounted together). */
export function StepUpDialogHost() {
  const [request, setRequest] = useState<{ done: (grant: StepUpGrant | null) => void } | null>(null);

  useEffect(
    () =>
      registerStepUpPrompt(
        (signal) =>
          new Promise((resolve) => {
            const done = (grant: StepUpGrant | null) => {
              // A late answer of a closed dialog must not close a newer one.
              setRequest((open) => (open?.done === done ? null : open));
              resolve(grant);
            };
            signal.addEventListener("abort", () => done(null));
            setRequest({ done });
          })
      ),
    []
  );

  return request ? <StepUpDialog onDone={request.done} /> : null;
}
