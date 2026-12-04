"use client";

import { useTranslations } from "next-intl";

import { Card, CardTitle, SectionLabel } from "@/components/ui/Card";
import { Toggle } from "@/components/ui/Controls";
import type { FederationSettings } from "@/lib/types";

/** The label of the incoming setting and the limits depend on the instance kind. Limits come from the environment. */
export function SettingsCard({
  settings,
  busy,
  onSoloJoins,
}: {
  settings: FederationSettings;
  busy: boolean;
  onSoloJoins: (accept: boolean) => void;
}) {
  const t = useTranslations("AdminFederation.settings");
  const solo = settings.kind === "solo";
  const { limits } = settings;
  const rows: [string, number][] = solo
    ? [[t("maxJoins"), limits.max_joins]]
    : [
        [t("maxLinks"), limits.max_links],
        [t("maxPlatformLinks"), limits.max_platform_links],
        [t("maxSoloLinks"), limits.max_solo_links],
      ];
  return (
    <Card className="flex flex-col gap-4">
      <CardTitle>{t("title")}</CardTitle>
      <Toggle
        checked={settings.accept_solo_joins}
        onChange={onSoloJoins}
        disabled={busy}
        label={solo ? t("soloPeerJoins") : t("soloJoins")}
      />
      {solo && <p className="text-[13px] text-muted">{t("soloPeerJoinsHelp")}</p>}
      <div className="flex flex-col gap-1.5">
        <SectionLabel>{t("limits")}</SectionLabel>
        <dl className="text-sm">
          {rows.map(([label, value]) => (
            <div key={label} className="flex justify-between gap-3 border-b border-border py-1">
              <dt className="text-muted">{label}</dt>
              <dd className="font-mono text-foreground">{value}</dd>
            </div>
          ))}
        </dl>
      </div>
    </Card>
  );
}
