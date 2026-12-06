import { useTranslations } from "next-intl";

import { apiUrl } from "@/lib/site";

const PROVIDER_LABELS: Record<string, string> = {
  google: "Google",
  microsoft: "Microsoft",
  github: "GitHub",
  linkedin: "LinkedIn",
};

/** One link per provider. The link redirects to `GET /auth/sso/{provider}/login`.
 * It is never a fetch: the OAuth2/OIDC flow needs a real browser navigation,
 * not an XHR call. Links show only when the provider is configured on the
 * instance and enabled at platform level (`GET /api/v1/config::sso_providers`,
 * already the intersection of both; see crates/noct-core). When the list is
 * empty (no SSO provider on the instance), login and registration stay
 * email/password only, and no placeholder is shown. */
export function SsoButtons({ providers }: { providers: string[] }) {
  const t = useTranslations("Auth");
  if (providers.length === 0) return null;

  return (
    <div className="flex flex-col gap-3.5">
      <div className="flex items-center gap-3 text-[13px] text-muted">
        <span className="h-px flex-1 bg-border" />
        {t("ssoDivider")}
        <span className="h-px flex-1 bg-border" />
      </div>
      <div className="flex flex-col gap-2">
        {providers.map((provider) => (
          <a
            key={provider}
            href={`${apiUrl()}/api/v1/auth/sso/${provider}/login`}
            className="inline-flex items-center justify-center gap-2 rounded-lg border border-border px-3.5 py-2 text-sm font-medium text-foreground no-underline transition hover:bg-foreground/5"
          >
            {t("ssoContinueWith", { provider: PROVIDER_LABELS[provider] ?? provider })}
          </a>
        ))}
      </div>
    </div>
  );
}
