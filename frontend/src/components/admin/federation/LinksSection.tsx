"use client";

import { useLocale, useTranslations } from "next-intl";
import { Fragment } from "react";

import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { Pill } from "@/components/ui/Pill";
import { formatDateTime } from "@/lib/format";
import type { FederationInstanceKind, FederationLink, FederationMode } from "@/lib/types";

export interface LinkActions {
  accept: (link: FederationLink, mode: FederationMode) => void;
  reject: (link: FederationLink) => void;
  /** Asks for confirmation. */
  revoke: (link: FederationLink) => void;
  /** Asks for confirmation. */
  remove: (link: FederationLink) => void;
}

type Sharing = "both" | "out" | "in" | "none";

/** What this instance shares. A pending link shows the result of the requested mode:
 * the requester shares with the receiver. */
function sharingOf(link: FederationLink): Sharing {
  if (link.state === "active") {
    if (!link.effective) return "none";
    if (link.share_out && link.share_in) return "both";
    return link.share_out ? "out" : link.share_in ? "in" : "none";
  }
  if (link.state !== "pending_in" && link.state !== "pending_out") return "none";
  if (link.requested_mode === "two_way") return "both";
  return link.direction === "outbound" ? "out" : "in";
}

/** The modes that this instance may grant to a received request. A solo instance accepts only a solo peer, two way.
 * A platform accepts a platform in the requested mode or one way, and a solo peer one way only. */
function acceptModes(local: FederationInstanceKind, link: FederationLink): FederationMode[] {
  const twoWay = link.requested_mode === "two_way" && link.peer_kind === local;
  const oneWay = local === "platform";
  return [...(twoWay ? (["two_way"] as const) : []), ...(oneWay ? (["one_way"] as const) : [])];
}

function LinkCard({ kind, link, busy, actions }: { kind: FederationInstanceKind; link: FederationLink; busy: boolean; actions: LinkActions }) {
  const t = useTranslations("AdminFederation");
  const locale = useLocale();
  const date = (iso: string) => formatDateTime(iso, locale);
  const pending = link.state === "pending_in" || link.state === "pending_out";
  const sharing = t(`sharing.${sharingOf(link)}`);
  const button = (label: string, onClick: () => void, variant: "primary" | "secondary" | "danger" = "secondary") => (
    <Button variant={variant} size="sm" disabled={busy} onClick={onClick}>
      {label}
    </Button>
  );
  return (
    <Card>
      <div className="flex flex-col gap-2 text-sm">
        {/* Remote strings: plain text only, never markup or links. */}
        <h3 className="break-all font-serif text-[17px] text-foreground">{link.peer_fqdn}</h3>
        <div className="flex flex-wrap gap-2">
          <Pill tone={link.state === "active" ? "ok" : pending ? "info" : "neutral"}>{t(`state.${link.state}`)}</Pill>
          {link.downgraded && <Pill tone="warn">{t("links.downgraded")}</Pill>}
          {link.state === "pending_out" && !link.delivered && <Pill tone="warn">{t("links.undelivered")}</Pill>}
          {/* Only a positive report is shown: false and null carry no judgement. */}
          {link.dnssec === true && <Pill tone="info">{t("links.dnssec")}</Pill>}
        </div>
        <p className="text-foreground">{pending ? t("sharing.ifAccepted", { text: sharing }) : sharing}</p>
        {link.state === "active" && !link.effective && <p className="text-warn">{t("links.ineffective")}</p>}
        <p className="text-[13px] text-muted">
          {[
            t("links.kindLabel", { kind: t(`kind.${link.peer_kind}`) }),
            t("links.requested", { mode: t(`mode.${link.requested_mode}`) }),
            link.mode && t("links.granted", { mode: t(`mode.${link.mode}`) }),
            t("links.created", { date: date(link.created_at) }),
            pending && t("links.expires", { date: date(link.expires_at) }),
            !pending && link.decided_at && t("links.decided", { date: date(link.decided_at) }),
          ]
            .filter(Boolean)
            .join(" · ")}
        </p>
        {link.message && (
          <div>
            <p className="text-xs font-semibold text-muted">{t("links.message")}</p>
            <p className="whitespace-pre-wrap break-words text-foreground">{link.message}</p>
          </div>
        )}
        <div className="flex flex-wrap gap-2">
          {link.state === "pending_in" && (
            <>
              {acceptModes(kind, link).map((mode) => {
                const label =
                  link.requested_mode === "one_way" ? "accept" : mode === "two_way" ? "acceptTwoWay" : "acceptOneWay";
                // The first offered mode is the primary action.
                const primary = mode === acceptModes(kind, link)[0];
                return (
                  <Fragment key={mode}>
                    {button(t(`links.${label}`), () => actions.accept(link, mode), primary ? "primary" : "secondary")}
                  </Fragment>
                );
              })}
              {button(t("links.reject"), () => actions.reject(link))}
            </>
          )}
          {link.state === "pending_out" && button(t("links.cancel"), () => actions.revoke(link))}
          {link.state === "active" && button(t("links.revoke"), () => actions.revoke(link))}
          {button(t("links.delete"), () => actions.remove(link), "danger")}
        </div>
      </div>
    </Card>
  );
}

const GROUPS = [
  { key: "pendingIn", states: ["pending_in"] },
  { key: "outgoing", states: ["pending_out"] },
  { key: "active", states: ["active"] },
  { key: "closed", states: ["rejected", "cancelled", "expired", "revoked"] },
] as const;

export function LinksSection({
  kind,
  links,
  busy,
  actions,
}: {
  /** The kind of this instance. */
  kind: FederationInstanceKind;
  links: FederationLink[];
  busy: boolean;
  actions: LinkActions;
}) {
  const t = useTranslations("AdminFederation.links");
  return (
    <>
      {GROUPS.map((group) => {
        const rows = links.filter((l) => (group.states as readonly string[]).includes(l.state));
        return (
          <section key={group.key} aria-label={t(group.key)} className="flex flex-col gap-3">
            <CardTitle>{t(group.key)}</CardTitle>
            {rows.length === 0 && <p className="text-sm text-muted">{t("empty")}</p>}
            {rows.map((link) => (
              <LinkCard key={link.id} kind={kind} link={link} busy={busy} actions={actions} />
            ))}
          </section>
        );
      })}
    </>
  );
}
