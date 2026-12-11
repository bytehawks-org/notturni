"use client";

import { useTranslations } from "next-intl";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { Suspense, useEffect, useRef, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { safeNextPath } from "@/lib/access-required";
import { ApiClientError, api } from "@/lib/api";

/** Personal domain of a Space: exchanges the one-time code from the platform sign-in for a session of
 * this domain (host-only cookies), then reloads the page asked for, so the session is read at startup. */
export default function DomainSignInPage() {
  return (
    <Suspense>
      <DomainSignIn />
    </Suspense>
  );
}

function DomainSignIn() {
  const t = useTranslations("Auth");
  const searchParams = useSearchParams();
  const [error, setError] = useState<string | null>(null);
  const started = useRef(false);

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    const code = searchParams.get("code");
    const next = safeNextPath(searchParams.get("next")) ?? "/";
    if (!code) {
      window.location.replace(next);
      return;
    }
    api.auth
      .redeemDomainHandoff(code)
      .then(() => window.location.replace(next))
      .catch((err) => setError(err instanceof ApiClientError ? err.message : t("domainSignInFailed")));
  }, [searchParams, t]);

  return (
    <main className="flex flex-1 items-center justify-center px-6 py-16">
      <div className="w-full max-w-sm">
        {error ? (
          <div className="flex flex-col gap-4">
            <Alert kind="error">{error}</Alert>
            <Link href="/login" className="text-primary no-underline hover:underline">
              {t("domainSignInRetry")}
            </Link>
          </div>
        ) : (
          <p className="text-[15px] text-muted" role="status">
            {t("domainSigningIn")}
          </p>
        )}
      </div>
    </main>
  );
}
