"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { Card, CardTitle } from "@/components/ui/Card";
import { Toggle } from "@/components/ui/Controls";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { useExperimentalFeatures } from "@/lib/experimental";
import type { ModuleInfo } from "@/lib/types";

const POLL_MS = 3000;

/** Experimental features (`NOCT_EXPERIMENTAL_FEATURES`): set at install time only, shown read-only. */
const EXPERIMENTAL_FEATURES = ["wiki", "docs"] as const;

function errorMessage(err: unknown, fallback: string): string {
  return err instanceof ApiClientError ? err.message : fallback;
}

/** Why a module cannot be switched now: a required module is off, or an active module needs it. */
export function blockedReason(m: ModuleInfo, all: ModuleInfo[]): { kind: "requires" | "requiredBy"; modules: string[] } | null {
  if (m.kind === "core") return null;
  if (m.enabled) return m.required_by.length > 0 ? { kind: "requiredBy", modules: m.required_by } : null;
  const on = new Set(all.filter((o) => o.enabled).map((o) => o.name));
  const missing = m.requires.filter((r) => !on.has(r));
  return missing.length > 0 ? { kind: "requires", modules: missing } : null;
}

/** Modules of the platform (super admin): optional ones switch on and off at runtime, with a fresh
 * step-up; core ones are listed read-only. The page follows the switch until every replica runs it. */
export default function AdminModulesPage() {
  const { authFetch } = useAuth();
  const t = useTranslations("AdminModules");
  const tc = useTranslations("Common");
  const experimental = useExperimentalFeatures();
  const notify = useToast();
  const [modules, setModules] = useState<ModuleInfo[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const load = useCallback(() => {
    authFetch((token) => api.admin.modules.list(token))
      .then(setModules)
      .catch((err) => setError(errorMessage(err, tc("unexpectedError"))));
  }, [authFetch, tc]);
  useEffect(load, [load]);

  const pending = modules?.some((m) => m.pending) ?? false;
  useEffect(() => {
    if (!pending) return;
    const timer = setInterval(load, POLL_MS);
    return () => clearInterval(timer);
  }, [pending, load]);

  async function toggle(m: ModuleInfo, enable: boolean) {
    setBusy(m.name);
    setError(null);
    try {
      const updated = await authFetch((token) =>
        enable ? api.admin.modules.enable(token, m.name) : api.admin.modules.disable(token, m.name)
      );
      setModules((list) => (list ?? []).map((o) => (o.name === updated.name ? updated : o)));
      notify(enable ? t("enabled", { name: m.name }) : t("disabled", { name: m.name }));
      // required_by of the other modules changes too
      load();
    } catch (err) {
      setError(errorMessage(err, tc("unexpectedError")));
    } finally {
      setBusy(null);
    }
  }

  if (!modules) return error ? <Alert kind="error">{error}</Alert> : <SkeletonRows rows={8} />;

  const optional = modules.filter((m) => m.kind === "optional");
  const core = modules.filter((m) => m.kind === "core");
  const lastError = modules.find((m) => m.error)?.error;
  const wikiModuleOn = modules.find((m) => m.name === "wiki")?.active ?? false;

  return (
    <div className="flex flex-col gap-6">
      <div>
        <h1 className="text-2xl font-semibold text-foreground">{t("title")}</h1>
        <p className="mt-1 text-sm text-muted">{t("intro")}</p>
      </div>
      {error && <Alert kind="error">{error}</Alert>}
      {lastError && <Alert kind="error">{t("lastError", { error: lastError })}</Alert>}
      {pending && <Alert kind="info">{t("pending")}</Alert>}

      <Card>
        <CardTitle>{t("experimentalTitle")}</CardTitle>
        <p className="mt-1 text-[13px] text-muted">{t("experimentalIntro")}</p>
        <ul className="mt-3 flex flex-col divide-y divide-border">
          {EXPERIMENTAL_FEATURES.map((feature) => {
            const on = experimental.includes(feature);
            return (
              <li key={feature} className={`flex flex-wrap items-start justify-between gap-4 py-3 text-sm ${on ? "" : "opacity-60"}`}>
                <div className="min-w-0 flex-1">
                  <div className="font-mono font-medium text-foreground">{feature}</div>
                  <p className="mt-0.5 text-[13px] text-muted">{t(`experimental.${feature}`)}</p>
                  {!on && <p className="mt-1 text-[12px] text-warn">{t("experimentalHowTo", { feature })}</p>}
                  {on && !wikiModuleOn && <p className="mt-1 text-[12px] text-warn">{t("experimentalNeedsWiki")}</p>}
                </div>
                <div className="w-40 shrink-0">
                  <Toggle checked={on} onChange={() => undefined} disabled label={on ? t("stateActive") : t("experimentalOff")} />
                </div>
              </li>
            );
          })}
        </ul>
      </Card>

      <Card>
        <CardTitle>{t("optionalTitle")}</CardTitle>
        <ul className="mt-3 flex flex-col divide-y divide-border">
          {optional.map((m) => {
            const blocked = blockedReason(m, modules);
            return (
              <li key={m.name} className="flex flex-wrap items-start justify-between gap-4 py-3 text-sm">
                <div className="min-w-0 flex-1">
                  <div className="font-mono font-medium text-foreground">
                    {m.name} <span className="font-sans text-[12px] font-normal text-muted">v{m.version}</span>
                  </div>
                  <p className="mt-0.5 text-[13px] text-muted">{m.description}</p>
                  <p className="mt-1 text-[12px] text-muted">
                    {m.requires.length > 0 && t("requires", { modules: m.requires.join(", ") })}
                    {m.requires.length > 0 && " · "}
                    {m.default_enabled ? t("defaultOn") : t("defaultOff")}
                    {m.off_in_solo && ` · ${t("offInSolo")}`}
                  </p>
                  {m.locked && <p className="mt-1 text-[12px] text-warn">{t("locked")}</p>}
                  {!m.locked && blocked && (
                    <p className="mt-1 text-[12px] text-warn">
                      {t(blocked.kind === "requires" ? "blockedRequires" : "blockedRequiredBy", { modules: blocked.modules.join(", ") })}
                    </p>
                  )}
                </div>
                <div className="w-40 shrink-0">
                  <Toggle
                    checked={m.enabled}
                    onChange={(v) => toggle(m, v)}
                    disabled={busy !== null || blocked !== null || m.locked}
                    label={m.pending ? t("statePending") : m.active ? t("stateActive") : t("stateInactive")}
                  />
                </div>
              </li>
            );
          })}
        </ul>
      </Card>

      <Card>
        <CardTitle>{t("coreTitle")}</CardTitle>
        <p className="mt-1 text-[13px] text-muted">{t("coreIntro")}</p>
        <ul className="mt-3 flex flex-wrap gap-2">
          {core.map((m) => (
            <li key={m.name} title={m.description} className="rounded-md border border-border px-2 py-1 font-mono text-[12px] text-muted">
              {m.name}
            </li>
          ))}
        </ul>
      </Card>
    </div>
  );
}
