"use client";

import { useTranslations } from "next-intl";
import { type FormEvent, useEffect, useState } from "react";

import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { SegmentedControl } from "@/components/ui/Controls";
import { FieldGroup, Input, Label, TextArea } from "@/components/ui/Field";
import type { FederationInstanceKind, FederationMode } from "@/lib/types";

const MAX_MESSAGE = 500;

export function NewLinkForm({
  kind,
  busy,
  prefillFqdn = "",
  onSubmit,
}: {
  kind: FederationInstanceKind;
  busy: boolean;
  /** Initial host name, for example from the directory. The parent remounts the form (new `key`) to set it again. */
  prefillFqdn?: string;
  /** Resolves `true` when the request is saved: the form is then cleared. */
  onSubmit: (payload: { fqdn: string; mode: FederationMode; message?: string }) => Promise<boolean>;
}) {
  const t = useTranslations("AdminFederation.create");
  const tm = useTranslations("AdminFederation.mode");
  const solo = kind === "solo";
  const [fqdn, setFqdn] = useState(prefillFqdn);

  // A pre-filled form is the result of a click elsewhere on the page: bring it into view.
  useEffect(() => {
    if (!prefillFqdn) return;
    const input = document.getElementById("fed-fqdn");
    input?.focus();
    input?.scrollIntoView?.({ block: "center" });
  }, [prefillFqdn]);
  const [chosen, setChosen] = useState<FederationMode>("one_way");
  const [message, setMessage] = useState("");
  // On a solo instance the mode follows the peer: one way to a platform, two way to a solo instance.
  const help = solo
    ? chosen === "one_way" ? t("soloPlatformHelp") : t("soloPeerHelp")
    : chosen === "one_way" ? t("oneWayHelp") : t("twoWayHelp");

  async function submit(e: FormEvent) {
    e.preventDefault();
    const text = message.trim();
    if (await onSubmit({ fqdn: fqdn.trim(), mode: chosen, ...(text ? { message: text } : {}) })) {
      setFqdn("");
      setMessage("");
    }
  }

  return (
    <form onSubmit={submit}>
      <Card>
        <CardTitle>{t("title")}</CardTitle>
        <div className="mt-4">
          <FieldGroup>
            <Label htmlFor="fed-fqdn">{t("fqdn")}</Label>
            <Input id="fed-fqdn" required maxLength={253} placeholder="example.com" value={fqdn} onChange={(e) => setFqdn(e.target.value)} />
          </FieldGroup>
          <FieldGroup className="gap-1.5">
            <span className="text-xs font-semibold uppercase tracking-[.04em] text-muted">{solo ? t("peer") : t("mode")}</span>
            <SegmentedControl<FederationMode>
              value={chosen}
              options={[
                { value: "one_way", label: solo ? t("soloPlatform") : tm("one_way") },
                { value: "two_way", label: solo ? t("soloPeer") : tm("two_way") },
              ]}
              onChange={setChosen}
            />
          </FieldGroup>
          <p className="mb-4 text-[13px] text-muted">{help}</p>
          <FieldGroup>
            <Label htmlFor="fed-message" hint={`${message.length} / ${MAX_MESSAGE}`}>
              {t("message")}
            </Label>
            <TextArea id="fed-message" rows={3} maxLength={MAX_MESSAGE} value={message} onChange={(e) => setMessage(e.target.value)} />
          </FieldGroup>
          <Button type="submit" disabled={busy || !fqdn.trim()}>
            {t("submit")}
          </Button>
        </div>
      </Card>
    </form>
  );
}
