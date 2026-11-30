"use client";

import { useTranslations } from "next-intl";
import { useMemo, useState } from "react";

import { Button } from "@/components/ui/Button";
import { SegmentedControl } from "@/components/ui/Controls";
import { Input, Label } from "@/components/ui/Field";
import { Pill } from "@/components/ui/Pill";
import { formatDateTime } from "@/lib/format";
import type { DirectoryEntry, FederationLink } from "@/lib/types";

/** Rows shown at a time. The list can hold up to 2000 entries: the rest comes with "show more". */
export const PAGE_SIZE = 50;

/** Links that no longer count as a connection: a new request is allowed for them. */
const CLOSED_LINK_STATES = new Set(["rejected", "cancelled", "expired", "revoked"]);

/** Only plain host names get a link, so a remote value never becomes a URL with another scheme or path. */
const HOST = /^[a-z0-9-]+(\.[a-z0-9-]+)*$/i;

type Filter = "all" | "active" | "unreachable";

/** Search and filter run in the browser over the entries already loaded. */
export function DirectoryEntries({
  entries,
  links,
  self,
  locale,
  onRequestLink,
}: {
  entries: DirectoryEntry[];
  links: FederationLink[];
  /** Host name of this instance: its own entry gets no request button. */
  self: string;
  locale: string;
  onRequestLink: (fqdn: string) => void;
}) {
  const t = useTranslations("AdminFederation.directory.entries");
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [limit, setLimit] = useState(PAGE_SIZE);

  const linked = useMemo(
    () => new Set(links.filter((l) => !CLOSED_LINK_STATES.has(l.state)).map((l) => l.peer_fqdn.toLowerCase())),
    [links]
  );

  const matching = useMemo(() => {
    const q = query.trim().toLowerCase();
    return entries.filter(
      (e) =>
        (filter === "all" || e.status === filter) &&
        (!q || [e.fqdn, e.name, e.description].some((v) => v.toLowerCase().includes(q)))
    );
  }, [entries, query, filter]);

  function changeQuery(value: string) {
    setQuery(value);
    setLimit(PAGE_SIZE);
  }

  function changeFilter(value: Filter) {
    setFilter(value);
    setLimit(PAGE_SIZE);
  }

  if (entries.length === 0) return <p className="text-sm text-muted">{t("empty")}</p>;

  const shown = matching.slice(0, limit);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-end gap-3">
        <div className="min-w-0 flex-1">
          <Label htmlFor="fed-dir-search">{t("search")}</Label>
          <Input id="fed-dir-search" type="search" value={query} onChange={(e) => changeQuery(e.target.value)} />
        </div>
        <SegmentedControl<Filter>
          value={filter}
          options={[
            { value: "all", label: t("filter.all") },
            { value: "active", label: t("filter.active") },
            { value: "unreachable", label: t("filter.unreachable") },
          ]}
          onChange={changeFilter}
        />
      </div>
      <p className="text-xs text-muted" role="status">
        {t("count", { shown: shown.length, total: matching.length })}
      </p>
      {matching.length === 0 && <p className="text-sm text-muted">{t("noMatch")}</p>}
      <ul className="flex flex-col gap-2">
        {shown.map((e) => {
          const own = e.fqdn.toLowerCase() === self.toLowerCase();
          const known = linked.has(e.fqdn.toLowerCase());
          return (
            <li key={e.fqdn} className="flex flex-col gap-1 border-b border-border pb-2 text-sm">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="min-w-0 break-all font-mono text-foreground">{e.fqdn}</p>
                <Pill tone={e.status === "active" ? "ok" : "neutral"}>{t(`status.${e.status}`)}</Pill>
              </div>
              {e.name && <p className="break-words text-foreground">{e.name}</p>}
              {e.description && <p className="break-words text-muted">{e.description}</p>}
              {e.languages.length > 0 && <p className="text-xs text-muted">{t("languages", { languages: e.languages.join(", ") })}</p>}
              {e.last_verified_at && (
                <p className="text-xs text-muted">{t("verified", { date: formatDateTime(e.last_verified_at, locale) })}</p>
              )}
              <div className="flex flex-wrap items-center gap-3">
                {HOST.test(e.fqdn) && (
                  <a
                    className="text-xs text-primary underline"
                    href={`https://${e.fqdn}`}
                    target="_blank"
                    rel="noopener noreferrer nofollow"
                  >
                    {t("visit")}
                  </a>
                )}
                {own ? (
                  <span className="text-xs text-muted">{t("self")}</span>
                ) : known ? (
                  <span className="text-xs text-muted">{t("linked")}</span>
                ) : (
                  <Button variant="secondary" size="sm" onClick={() => onRequestLink(e.fqdn)}>
                    {t("request")}
                  </Button>
                )}
              </div>
            </li>
          );
        })}
      </ul>
      {limit < matching.length && (
        <div>
          <Button variant="secondary" size="sm" onClick={() => setLimit((n) => n + PAGE_SIZE)}>
            {t("showMore")}
          </Button>
        </div>
      )}
      <p className="text-xs text-muted">{t("requestHint")}</p>
    </div>
  );
}
