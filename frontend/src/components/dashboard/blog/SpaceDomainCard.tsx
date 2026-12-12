"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useState, type FormEvent } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { FieldGroup, Input, Label } from "@/components/ui/Field";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { Blog, BlogDomain } from "@/lib/types";

/** One DNS record to copy: name and value. */
function DnsRecord({ type, name, value }: { type: string; name: string; value: string }) {
  const t = useTranslations("SpaceDomain");
  return (
    <div className="flex flex-col gap-1 rounded-lg border border-border px-3 py-2 text-[13px]">
      <span className="text-muted">{type}</span>
      <code className="break-all font-mono text-foreground">{name}</code>
      <div className="flex items-center gap-2">
        <code className="min-w-0 flex-1 break-all font-mono text-foreground">{value}</code>
        <Button variant="ghost" size="sm" type="button" onClick={() => navigator.clipboard?.writeText(value).catch(() => undefined)}>
          {t("copy")}
        </Button>
      </div>
    </div>
  );
}

/** Personal domain of a Space (`custom_domains` module): claim, DNS instructions, verification, removal.
 * Owner only; the other members see the active domain, if any. Platform mode only (hidden in solo). */
export function SpaceDomainCard({ blog, isOwner }: { blog: Blog; isOwner: boolean }) {
  const { authFetch } = useAuth();
  const t = useTranslations("SpaceDomain");
  const [current, setCurrent] = useState<BlogDomain | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [unavailable, setUnavailable] = useState(false);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [confirmRemove, setConfirmRemove] = useState(false);

  const load = useCallback(() => {
    if (!isOwner) return;
    authFetch((token) => api.blogs.domain.get(token, blog.slug))
      .then((d) => setCurrent(d))
      .catch((e) => {
        // 404: no domain yet, or the module is off (then the PUT answers 404 too)
        if (!(e instanceof ApiClientError && e.status === 404)) setError(e instanceof Error ? e.message : String(e));
      })
      .finally(() => setLoaded(true));
  }, [authFetch, blog.slug, isOwner]);
  useEffect(load, [load]);

  if (!isOwner) {
    return <p className="text-[13px] text-muted">{blog.custom_domain ? t("activeReadOnly", { domain: blog.custom_domain }) : t("ownerOnly")}</p>;
  }

  async function run<T>(action: () => Promise<T>, done: (value: T) => void) {
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      done(await action());
    } catch (e) {
      if (e instanceof ApiClientError && e.status === 404 && !current) setUnavailable(true);
      else setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  function save(event: FormEvent) {
    event.preventDefault();
    run(
      () => authFetch((token) => api.blogs.domain.set(token, blog.slug, input)),
      (d) => {
        setCurrent(d);
        setInput("");
      },
    );
  }

  function verify() {
    run(
      () => authFetch((token) => api.blogs.domain.verify(token, blog.slug)),
      (d) => {
        setCurrent(d);
        setMessage(t("verified"));
      },
    );
  }

  function remove() {
    setConfirmRemove(false);
    run(
      () => authFetch((token) => api.blogs.domain.remove(token, blog.slug)),
      () => setCurrent(null),
    );
  }

  if (!loaded) return null;
  if (unavailable) return <Alert kind="info">{t("unavailable")}</Alert>;

  return (
    <div className="flex flex-col gap-3">
      <p className="text-[13px] text-muted">{t("intro")}</p>
      {error && <Alert kind="error">{error}</Alert>}
      {message && <Alert kind="success">{message}</Alert>}

      {current ? (
        <div className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center gap-2 text-sm">
            <span className="font-mono text-foreground">{current.domain}</span>
            <span
              className={`rounded-full px-2 py-0.5 text-[12px] font-semibold ${current.active ? "bg-primary/10 text-primary" : current.status === "failed" ? "bg-danger/10 text-danger" : "bg-foreground/5 text-muted"}`}
            >
              {current.active ? t("status.active") : t(`status.${current.status}`)}
            </span>
          </div>
          {current.status === "verified" && !current.active && <Alert kind="info">{t("notPublic")}</Alert>}
          {current.status !== "verified" && (
            <>
              <p className="text-[13px] text-muted">{t("txtHelp")}</p>
              <DnsRecord type="TXT" name={current.txt_record_name} value={current.txt_record_value} />
            </>
          )}
          {current.apex ? (
            <>
              <p className="text-[13px] text-muted">{t("apexHelp")}</p>
              {current.a_records.map((ip) => (
                <DnsRecord key={ip} type="A" name={current.domain} value={ip} />
              ))}
              {current.aaaa_records.map((ip) => (
                <DnsRecord key={ip} type="AAAA" name={current.domain} value={ip} />
              ))}
              {current.a_records.length + current.aaaa_records.length === 0 && (
                <Alert kind="info">{t("apexNoAddresses", { target: current.cname_target })}</Alert>
              )}
            </>
          ) : (
            <>
              <p className="text-[13px] text-muted">{t("cnameHelp")}</p>
              <DnsRecord type="CNAME" name={current.domain} value={current.cname_target} />
            </>
          )}
          <p className="text-[13px] text-muted">{t("redirectNote")}</p>
          <div className="flex flex-wrap gap-2">
            {current.status !== "verified" && (
              <Button size="sm" onClick={verify} disabled={busy}>
                {t("verify")}
              </Button>
            )}
            <Button size="sm" variant="secondary" onClick={() => setConfirmRemove(true)} disabled={busy}>
              {t("remove")}
            </Button>
          </div>
        </div>
      ) : (
        <form onSubmit={save} className="flex max-w-md flex-col gap-2">
          <FieldGroup className="mb-0">
            <Label htmlFor="blog-domain">{t("label")}</Label>
            <Input
              id="blog-domain"
              value={input}
              onChange={(e) => setInput(e.target.value)}
              placeholder={`${blog.slug}.example.com`}
              autoComplete="off"
            />
          </FieldGroup>
          <div>
            <Button size="sm" type="submit" disabled={busy || !input.trim()}>
              {t("save")}
            </Button>
          </div>
        </form>
      )}

      <ConfirmDialog
        open={confirmRemove}
        title={t("removeTitle")}
        body={t("removeBody")}
        confirmText={current?.domain ?? ""}
        confirmLabel={t("remove")}
        onCancel={() => setConfirmRemove(false)}
        onConfirm={remove}
      />
    </div>
  );
}
