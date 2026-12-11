"use client";

import { safeNextPath } from "@/lib/access-required";
import { useSiteName } from "@/components/SiteConfigProvider";
import { useTranslations } from "next-intl";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState, type FormEvent } from "react";

import { OtpInput, OTP_INPUT_LENGTH } from "@/components/auth/OtpInput";
import { SsoButtons } from "@/components/auth/SsoButtons";
import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { FieldGroup, Input, Label } from "@/components/ui/Field";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { isMfaRequired } from "@/lib/types";

const OTP_LENGTH = OTP_INPUT_LENGTH;

/** The `domain` parameter when it is a plausible host name; the backend accepts only active Space domains. */
function spaceDomainParam(value: string | null): string | null {
  const domain = value?.trim().toLowerCase() ?? "";
  return /^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(domain) ? domain : null;
}

export default function LoginPage() {
  return (
    <Suspense>
      <LoginForm />
    </Suspense>
  );
}

function LoginForm() {
  const siteName = useSiteName();
  const router = useRouter();
  const searchParams = useSearchParams();
  const { login, verifyMfa, user, accessToken } = useAuth();
  // Sign-in asked by the personal domain of a Space (see proxy.ts): after the sign-in, or at once with a
  // session already open, the session is carried there with a one-time code
  const domain = spaceDomainParam(searchParams.get("domain"));
  const t = useTranslations("Auth");
  const tc = useTranslations("Common");

  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [ssoProviders, setSsoProviders] = useState<string[]>([]);
  const [submitting, setSubmitting] = useState(false);

  // Arrives from a backend redirect after an SSO login (a real browser navigation, not a fetch).
  // crates/noct-auth cannot return the challenge in the body of a response read by JS,
  // so it passes it in the query string. The initial state is read directly from
  // useSearchParams(), available already at the first render, not from an effect
  // that would call setState synchronously. `mfa_challenge`/`mfa_method`
  // arrive when the account already has MFA enabled (pending provider link).
  // `sso_error` is for a provider that is not configured, denied by the user, or without an available email.
  const [challenge, setChallenge] = useState<string | null>(() => searchParams.get("mfa_challenge"));
  const [mfaMethod, setMfaMethod] = useState<string | null>(() => searchParams.get("mfa_method"));
  const [error, setError] = useState<string | null>(() => (searchParams.get("sso_error") ? t("ssoError") : null));

  useEffect(() => {
    api.config
      .get()
      .then((c) => setSsoProviders(c.sso_providers ?? []))
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    if (!domain || !user || !accessToken) return;
    let cancelled = false;
    api.auth
      .domainHandoff(accessToken, domain)
      .then(({ code }) => {
        if (cancelled) return;
        const target = new URL(`https://${domain}/accesso-dominio`);
        target.searchParams.set("code", code);
        const next = safeNextPath(searchParams.get("next"));
        if (next) target.searchParams.set("next", next);
        window.location.assign(target.toString());
      })
      .catch((err) => {
        if (!cancelled) setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
      });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [domain, user, accessToken]);

  // Clears the query string read above, so it is not visible or
  // reloadable from the browser history.
  useEffect(() => {
    if (searchParams.get("mfa_challenge") || searchParams.get("sso_error")) {
      router.replace("/login");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function handleLogin(event: FormEvent) {
    event.preventDefault();
    setError(null);
    setSubmitting(true);
    try {
      const res = await login(email, password);
      if (isMfaRequired(res)) {
        setChallenge(res.challenge);
        setMfaMethod(res.method);
      } else if (!domain) {
        router.push(safeNextPath(searchParams.get("next")) ?? "/dashboard");
      }
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
    } finally {
      setSubmitting(false);
    }
  }

  async function handleVerify(event: FormEvent) {
    event.preventDefault();
    if (!challenge) return;
    setError(null);
    setSubmitting(true);
    try {
      await verifyMfa(challenge, code);
      if (!domain) router.push(safeNextPath(searchParams.get("next")) ?? "/dashboard");
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
    } finally {
      setSubmitting(false);
    }
  }

  function handleBack() {
    setChallenge(null);
    setMfaMethod(null);
    setCode("");
    setError(null);
  }

  return (
    <main className="flex flex-1 items-center justify-center px-6 py-16">
      <div className="w-full max-w-sm">
        <Link href="/" className="font-serif text-2xl font-semibold text-foreground no-underline">
          {siteName}
        </Link>

        {!challenge ? (
          <form onSubmit={handleLogin} className="mt-7 flex flex-col gap-6">
            <div className="flex flex-col gap-1.5">
              <h1 className="font-serif text-[30px] font-medium leading-[1.15] text-foreground">{t("welcomeBack")}</h1>
              <p className="text-[15px] text-muted">{domain ? t("loginForDomain", { domain }) : t("loginIntro")}</p>
            </div>

            <div className="flex flex-col gap-3.5">
              <FieldGroup className="mb-0">
                <Label htmlFor="email">{t("email")}</Label>
                <Input
                  id="email"
                  type="email"
                  required
                  autoComplete="email"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                />
              </FieldGroup>
              <FieldGroup className="mb-0">
                <Label htmlFor="password">{t("password")}</Label>
                <Input
                  id="password"
                  type="password"
                  required
                  autoComplete="current-password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                />
                <Link href="/forgot-password" className="mt-1 self-end text-[13px] text-muted no-underline hover:text-primary hover:underline">
                  {t("forgotPassword")}
                </Link>
              </FieldGroup>
            </div>

            {error && <Alert kind="error">{error}</Alert>}

            <Button type="submit" size="lg" disabled={submitting}>
              {submitting ? t("signingIn") : t("continue")}
            </Button>

            <SsoButtons providers={ssoProviders} />

            <p className="text-center text-[13px] leading-relaxed text-muted">
              {t("noAccount")}{" "}
              <Link href="/register" className="text-primary no-underline hover:underline">
                {t("createOne")}
              </Link>
            </p>
          </form>
        ) : (
          <form onSubmit={handleVerify} className="mt-7 flex flex-col gap-6">
            <button
              type="button"
              onClick={handleBack}
              className="self-start text-[15px] text-muted hover:text-foreground"
            >
              {tc("back")}
            </button>

            <div className="flex flex-col gap-1.5">
              <span className="font-mono text-xs font-semibold uppercase tracking-[.06em] text-primary">
                {t("step2")}
              </span>
              <h1 className="font-serif text-[30px] font-medium leading-[1.15] text-foreground">
                {t("confirmYou")}
              </h1>
              <p className="text-[15px] leading-relaxed text-muted">
                {mfaMethod === "email" ? t("otpEmail") : t("otpApp")}
              </p>
            </div>

            <OtpInput
              value={code}
              onChange={setCode}
              legend={t("otpLegend")}
              digitLabel={(index, total) => t("otpDigitLabel", { index, total })}
            />

            {error && <Alert kind="error">{error}</Alert>}

            <Button type="submit" size="lg" disabled={submitting || code.length !== OTP_LENGTH}>
              {submitting ? t("verifying") : t("verify")}
            </Button>
          </form>
        )}
      </div>
    </main>
  );
}
