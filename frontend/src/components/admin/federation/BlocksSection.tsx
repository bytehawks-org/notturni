"use client";

import { useLocale, useTranslations } from "next-intl";
import { type FormEvent, useState } from "react";

import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { Input, Label } from "@/components/ui/Field";
import { Pill } from "@/components/ui/Pill";
import { formatDateTime } from "@/lib/format";
import type { FederationBlock, FederationNotice } from "@/lib/types";

export function BlocksSection({
  blocks,
  busy,
  onBlock,
  onUnblock,
}: {
  blocks: FederationBlock[];
  busy: boolean;
  /** Resolves `true` when the block is saved. */
  onBlock: (fqdn: string) => Promise<boolean>;
  onUnblock: (fqdn: string) => void;
}) {
  const t = useTranslations("AdminFederation.blocks");
  const locale = useLocale();
  const [fqdn, setFqdn] = useState("");

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (await onBlock(fqdn.trim())) setFqdn("");
  }

  return (
    <section aria-label={t("title")}>
      <Card className="flex flex-col gap-3">
        <CardTitle>{t("title")}</CardTitle>
        <p className="text-sm text-muted">{t("note")}</p>
        {blocks.length === 0 && <p className="text-sm text-muted">{t("empty")}</p>}
        <ul className="flex flex-col gap-2">
          {blocks.map((b) => (
            <li key={b.fqdn} className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-2 text-sm">
              <div className="min-w-0">
                <p className="break-all text-foreground">{b.fqdn}</p>
                {b.blocked_at && <p className="text-xs text-muted">{t("since", { date: formatDateTime(b.blocked_at, locale) })}</p>}
              </div>
              <Button variant="secondary" size="sm" disabled={busy} onClick={() => onUnblock(b.fqdn)}>
                {t("unblock")}
              </Button>
            </li>
          ))}
        </ul>
        <form onSubmit={submit} className="flex flex-wrap items-end gap-2">
          <div className="min-w-0 flex-1">
            <Label htmlFor="fed-block">{t("fqdn")}</Label>
            <Input id="fed-block" required maxLength={253} placeholder="example.com" value={fqdn} onChange={(e) => setFqdn(e.target.value)} />
          </div>
          <Button type="submit" variant="danger" disabled={busy || !fqdn.trim()}>
            {t("submit")}
          </Button>
        </form>
      </Card>
    </section>
  );
}

export function NoticesSection({
  notices,
  busy,
  onConfirm,
  onDismiss,
}: {
  notices: FederationNotice[];
  busy: boolean;
  onConfirm: (id: string) => void;
  onDismiss: (id: string) => void;
}) {
  const t = useTranslations("AdminFederation.notices");
  return (
    <section aria-label={t("title")}>
      <Card className="flex flex-col gap-3">
        <CardTitle>{t("title")}</CardTitle>
        <p className="text-sm text-muted">{t("note")}</p>
        {notices.length === 0 && <p className="text-sm text-muted">{t("empty")}</p>}
        <ul className="flex flex-col gap-2">
          {notices.map((n) => (
            <li key={n.id} className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-2 text-sm">
              <div className="min-w-0">
                <p className="break-all text-foreground">{t("blocked", { fqdn: n.blocked_fqdn })}</p>
                <p className="break-all text-xs text-muted">{t("proposal", { sender: n.sender_fqdn })}</p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <Pill tone={n.state === "proposed" ? "info" : "neutral"}>{t(`state.${n.state}`)}</Pill>
                {n.state === "proposed" && (
                  <>
                    <Button variant="danger" size="sm" disabled={busy} onClick={() => onConfirm(n.id)}>
                      {t("confirm")}
                    </Button>
                    <Button variant="secondary" size="sm" disabled={busy} onClick={() => onDismiss(n.id)}>
                      {t("dismiss")}
                    </Button>
                  </>
                )}
              </div>
            </li>
          ))}
        </ul>
      </Card>
    </section>
  );
}
