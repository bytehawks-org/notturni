"use client";

import { useTranslations } from "next-intl";
import Link from "next/link";
import Script from "next/script";
import { useRouter } from "next/navigation";
import { useState, type FormEvent } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { FieldGroup, FieldHelp, Input, Label } from "@/components/ui/Field";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { useNonce } from "@/lib/nonce-context";

/** Reader sign-up (solo), in two steps. Step 1 asks only for the email (and the captcha) and mails a code.
 * Step 2 asks for the code together with the username and password; after it the reader is signed in. */
export function ReaderSignupForm({ turnstileSiteKey }: { turnstileSiteKey: string | null }) {
  const t = useTranslations("Auth");
  const tc = useTranslations("Common");
  const router = useRouter();
  const nonce = useNonce();
  const { login } = useAuth();
  const [step, setStep] = useState<"email" | "code">("email");
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [repeatPassword, setRepeatPassword] = useState("");
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const mismatch = repeatPassword.length > 0 && password !== repeatPassword;

  async function handleEmail(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    const captcha = turnstileSiteKey
      ? ((new FormData(event.currentTarget).get("cf-turnstile-response") as string | null) ?? "")
      : undefined;
    if (turnstileSiteKey && !captcha) {
      setError(t("readerCaptchaMissing"));
      return;
    }
    setSubmitting(true);
    try {
      await api.auth.readerSignup({ email, captcha_token: captcha || undefined });
      setStep("code");
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
    } finally {
      setSubmitting(false);
    }
  }

  async function handleCode(event: FormEvent) {
    event.preventDefault();
    setError(null);
    if (password !== repeatPassword) {
      setError(t("repeatPasswordMismatch"));
      return;
    }
    setSubmitting(true);
    try {
      await api.auth.readerVerify({ email, code: code.trim(), username, password });
      await login(email, password);
      router.push("/dashboard/profile");
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
      setSubmitting(false);
    }
  }

  const legal = t.rich("legalNotice", {
    privacy: (chunks) => (
      <Link href="/p/privacy" target="_blank" className="text-primary no-underline hover:underline">
        {chunks}
      </Link>
    ),
    cookie: (chunks) => (
      <Link href="/p/cookie-policy" target="_blank" className="text-primary no-underline hover:underline">
        {chunks}
      </Link>
    ),
  });

  if (step === "code") {
    return (
      <form onSubmit={handleCode} className="mt-7 flex flex-col gap-6">
        <div className="flex flex-col gap-1.5">
          <h1 className="font-serif text-[30px] font-medium leading-[1.15] text-foreground">{t("createAccount")}</h1>
          <p className="text-[15px] text-muted">{t("readerCodeSent", { email })}</p>
        </div>
        <div className="flex flex-col gap-3.5">
          <FieldGroup className="mb-0">
            <Label htmlFor="reader-code">{t("readerCode")}</Label>
            <Input
              id="reader-code"
              required
              inputMode="numeric"
              autoComplete="one-time-code"
              pattern="[0-9]{6}"
              maxLength={6}
              value={code}
              onChange={(e) => setCode(e.target.value)}
            />
          </FieldGroup>
          <FieldGroup className="mb-0">
            <Label htmlFor="username">{t("username")}</Label>
            <Input id="username" required minLength={3} autoComplete="username" value={username} onChange={(e) => setUsername(e.target.value)} />
          </FieldGroup>
          <FieldGroup className="mb-0">
            <Label htmlFor="password">{t("password")}</Label>
            <Input
              id="password"
              type="password"
              required
              minLength={10}
              autoComplete="new-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              aria-describedby="password-help"
            />
            <FieldHelp id="password-help">{t("passwordHint")}</FieldHelp>
          </FieldGroup>
          <FieldGroup className="mb-0">
            <Label htmlFor="repeat-password">{t("repeatPassword")}</Label>
            <Input
              id="repeat-password"
              type="password"
              required
              minLength={10}
              autoComplete="new-password"
              value={repeatPassword}
              onChange={(e) => setRepeatPassword(e.target.value)}
            />
            {mismatch && <p className="mt-1 text-xs text-danger">{t("repeatPasswordMismatch")}</p>}
          </FieldGroup>
        </div>
        {error && <Alert kind="error">{error}</Alert>}
        <Button type="submit" size="lg" disabled={submitting || mismatch || code.trim().length !== 6}>
          {submitting ? t("readerConfirming") : t("readerConfirm")}
        </Button>
        <button
          type="button"
          onClick={() => {
            setStep("email");
            setCode("");
            setError(null);
          }}
          className="text-center text-[13px] text-primary hover:underline"
        >
          {t("readerBack")}
        </button>
      </form>
    );
  }

  return (
    <form onSubmit={handleEmail} className="mt-7 flex flex-col gap-6">
      {turnstileSiteKey && (
        <Script
          src="https://challenges.cloudflare.com/turnstile/v0/api.js"
          strategy="lazyOnload"
          async
          defer
          nonce={nonce ?? undefined}
        />
      )}
      <div className="flex flex-col gap-1.5">
        <h1 className="font-serif text-[30px] font-medium leading-[1.15] text-foreground">{t("createAccount")}</h1>
        <p className="text-[15px] text-muted">{t("readerSignupIntro")}</p>
      </div>
      <div className="flex flex-col gap-3.5">
        <FieldGroup className="mb-0">
          <Label htmlFor="email">{t("email")}</Label>
          <Input id="email" type="email" required autoComplete="email" value={email} onChange={(e) => setEmail(e.target.value)} />
        </FieldGroup>
        {turnstileSiteKey && <div className="cf-turnstile" data-sitekey={turnstileSiteKey} />}
      </div>
      {error && <Alert kind="error">{error}</Alert>}
      <p className="text-[13px] leading-relaxed text-muted">{legal}</p>
      <Button type="submit" size="lg" disabled={submitting}>
        {submitting ? t("readerSending") : t("readerSendCode")}
      </Button>
      <p className="text-center text-[13px] leading-relaxed text-muted">
        {t("haveAccount")}{" "}
        <Link href="/login" className="text-primary no-underline hover:underline">
          {t("signIn")}
        </Link>
      </p>
    </form>
  );
}
