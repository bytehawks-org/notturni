"use client";

import Link from "next/link";
import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";

import { useSiteFlags } from "@/components/SiteConfigProvider";
import { type SmtpSettingsClient, SmtpSettingsForm } from "@/components/admin/SmtpSettingsForm";
import { Alert } from "@/components/ui/Alert";
import { Card } from "@/components/ui/Card";
import { Toggle } from "@/components/ui/Controls";
import { Pill } from "@/components/ui/Pill";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { TenantSmtpSettings } from "@/lib/types";

/** A card is shown when the feature is allowed, or when there are saved settings to delete. */
const hasSaved = (view: TenantSmtpSettings) => view.configured || view.stale;

export type SmtpLevel = "blog" | "personal" | "site";

/** Saved settings without encryption while the platform does not allow it: sending fails. */
const refusedPlaintext = (view: TenantSmtpSettings) => view.security === "none" && !view.plaintext_allowed;

const isBroken = (view: TenantSmtpSettings) => view.problem !== null || refusedPlaintext(view);

/** Level used to send blog mail (backend cascade). A saved but broken level does not fall back: the send
 * fails. `null` when the personal settings are needed but not known. */
export function smtpLevelInUse(
  blog: TenantSmtpSettings,
  personal: TenantSmtpSettings | null
): { level: SmtpLevel; broken: boolean } | null {
  if (!blog.allowed) return { level: "site", broken: false };
  if (blog.configured) return { level: "blog", broken: isBroken(blog) };
  if (!personal) return null;
  if (personal.configured) return { level: "personal", broken: isBroken(personal) };
  return { level: "site", broken: false };
}

/** Loads the settings to decide whether to show the form, then follows every read and save of the form. */
function TenantSmtpCard({ blogSlug }: { blogSlug?: string }) {
  const { authFetch } = useAuth();
  const { isSolo } = useSiteFlags();
  const t = useTranslations("TenantSmtp");
  const tc = useTranslations("Common");
  const [view, setView] = useState<TenantSmtpSettings | null>(null);
  const [personal, setPersonal] = useState<TenantSmtpSettings | null>(null);
  const [error, setError] = useState<string | null>(null);

  const endpoint = blogSlug === undefined ? api.newsletter.mySmtp : api.newsletter.blogSmtp(blogSlug);
  const follow = async (request: Promise<TenantSmtpSettings>) => {
    const next = await request;
    setView(next);
    return next;
  };
  const client: SmtpSettingsClient<TenantSmtpSettings> = {
    load: () => follow(authFetch(endpoint.get)),
    save: (payload) => follow(authFetch((token) => endpoint.save(token, payload))),
    test: (payload) => authFetch((token) => endpoint.test(token, payload)),
    remove: () => authFetch(endpoint.remove),
  };

  useEffect(() => {
    // Mount only: the parent sets a `key` per target.
    client.load().catch((err) => setError(err instanceof ApiClientError ? err.message : tc("unexpectedError")));
    // Without the personal settings the level in use stays hidden.
    if (blogSlug !== undefined) authFetch(api.newsletter.mySmtp.get).then(setPersonal, () => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (!view) return error ? <Alert kind="error">{error}</Alert> : null;
  if (!view.allowed && !hasSaved(view)) return null;

  const isBlog = blogSlug !== undefined;
  const inUse = isBlog ? smtpLevelInUse(view, personal) : null;

  return (
    <div className="flex flex-col gap-3">
      {!view.allowed && <Alert>{t("disabled")}</Alert>}
      {view.stale && <Alert>{t("stale")}</Alert>}
      {refusedPlaintext(view) && <Alert kind="error">{t("plaintextRefused")}</Alert>}
      {inUse?.broken && (
        <Alert kind="error">
          {t(`broken.${inUse.level === "blog" ? "blog" : "personal"}`)}{" "}
          {inUse.level === "personal" && (
            <Link href="/dashboard/profile#email" className="underline">
              {t("openProfile")}
            </Link>
          )}
        </Alert>
      )}
      <SmtpSettingsForm<TenantSmtpSettings>
        client={client}
        title={t(isBlog ? "blogTitle" : "personalTitle")}
        description={
          <>
            {t(isBlog ? "blogNote" : "personalNote")} {t("processorNotice")}
            {!isSolo && ` ${t("platformNotice")}`}
          </>
        }
        badge={() =>
          inUse && (
            <Pill tone={inUse.broken ? "danger" : inUse.level === "site" ? "neutral" : "primary"}>
              {t(`${inUse.broken ? "failing" : "inUse"}.${inUse.level}`)}
            </Pill>
          )
        }
        canRemove={hasSaved}
        securityOptions={view.plaintext_allowed ? ["none", "starttls", "tls"] : ["starttls", "tls"]}
        allowed={view.allowed}
        removeText={{
          label: t("removeLabel"),
          title: t("removeTitle"),
          body: (text) => t("removeBody", { text }),
          done: t("removed"),
        }}
      />
    </div>
  );
}

/** SMTP of one blog. Render it for the blog owner only. */
export function BlogSmtpCard({ blogSlug }: { blogSlug: string }) {
  return <TenantSmtpCard key={blogSlug} blogSlug={blogSlug} />;
}

/** SMTP of the signed-in user. */
export function PersonalSmtpCard() {
  return <TenantSmtpCard />;
}

interface SwitchProps {
  allowed: boolean;
  onChange: (allowed: boolean) => Promise<void>;
}

/** Platform switch for blog and personal SMTP: platform installations, super admin only. */
export function CustomSmtpToggle(props: SwitchProps) {
  const { isSolo } = useSiteFlags();
  const t = useTranslations("TenantSmtp");
  if (isSolo) return null;
  return <SuperAdminSwitch {...props} label={t("toggleLabel")} hint={t("toggleHint")} />;
}

/** Allows blog and personal SMTP without encryption: every installation, super admin only. */
export function PlaintextSmtpToggle(props: SwitchProps) {
  const t = useTranslations("TenantSmtp");
  return <SuperAdminSwitch {...props} label={t("plaintextLabel")} hint={t("plaintextHint")} />;
}

function SuperAdminSwitch({ allowed, onChange, label, hint }: SwitchProps & { label: string; hint: string }) {
  const { user } = useAuth();
  const tc = useTranslations("Common");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (user?.platform_role !== "super_admin") return null;

  async function change(value: boolean) {
    setBusy(true);
    setError(null);
    try {
      await onChange(value);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Card className="flex flex-col gap-2">
      <Toggle checked={allowed} disabled={busy} onChange={change} label={label} />
      <p className="text-[13px] leading-relaxed text-muted">{hint}</p>
      {error && <Alert kind="error">{error}</Alert>}
    </Card>
  );
}
