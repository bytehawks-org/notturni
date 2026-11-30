"use client";

import { useLocale, useTranslations } from "next-intl";
import { useCallback, useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/Button";
import { api } from "@/lib/api";
import { formatDate } from "@/lib/format";
import type { FederationSearchItem, FederationSearchPage } from "@/lib/types";

/** The URL if a reader may follow it (`https`, or `http` in development), otherwise `null`. */
function safeUrl(raw: string): string | null {
  try {
    const url = new URL(raw);
    return url.protocol === "https:" || url.protocol === "http:" ? url.href : null;
  } catch {
    return null;
  }
}

interface State extends FederationSearchPage {
  query: string;
}

/** Search results of linked instances (platform only). The component stays empty until it has something to show,
 * and also after an error, so it never disturbs the local results. All remote strings are rendered as text. */
export function FederatedResults({ query }: { query: string }) {
  const t = useTranslations("FederatedSearch");
  const locale = useLocale();
  const [state, setState] = useState<State | null>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  const [loadFailed, setLoadFailed] = useState(false);
  // Aborts the requests of the current query; an aborted request must not change the state.
  const controller = useRef<AbortController | null>(null);

  const load = useCallback(
    async (previous: State | null) => {
      const signal = controller.current?.signal;
      try {
        const page = await api.federation.search(query, { cursor: previous?.next_cursor ?? undefined, signal });
        if (signal?.aborted) return;
        const known = new Set(previous?.items.map((item) => item.id));
        setState({
          query,
          items: [...(previous?.items ?? []), ...page.items.filter((item) => !known.has(item.id))],
          next_cursor: page.next_cursor,
          partial: [...new Set([...(previous?.partial ?? []), ...page.partial])],
        });
      } catch {
        if (!signal?.aborted && previous) setLoadFailed(true);
      } finally {
        if (!signal?.aborted) setLoadingMore(false);
      }
    },
    [query]
  );

  useEffect(() => {
    const current = new AbortController();
    controller.current = current;
    void load(null);
    return () => {
      current.abort();
      setLoadingMore(false);
      setLoadFailed(false);
    };
  }, [load]);

  // An answer for an older query is never shown.
  if (!state || state.query !== query) return null;
  if (state.items.length === 0 && state.partial.length === 0 && !state.next_cursor) return null;

  return (
    <section aria-labelledby="federated-title" className="flex flex-col gap-4 border-t border-border pt-7">
      <div className="flex flex-col gap-1">
        <h2 id="federated-title" className="font-serif text-2xl font-medium">{t("title")}</h2>
        <p className="text-[13px] text-muted">{t("hint")}</p>
      </div>
      {state.partial.length > 0 && (
        <p role="status" className="break-words text-[13px] text-muted">
          {t("partial", { instances: state.partial.join(", ") })}
        </p>
      )}
      <ul className="flex flex-col">
        {state.items.map((item) => (
          <FederatedItem key={item.id} item={item} locale={locale} />
        ))}
      </ul>
      {loadFailed && <p role="alert" className="text-[13px] text-muted">{t("loadError")}</p>}
      {state.next_cursor && (
        <Button
          variant="secondary"
          className="self-center"
          disabled={loadingMore}
          onClick={() => {
            setLoadingMore(true);
            setLoadFailed(false);
            void load(state);
          }}
        >
          {loadingMore ? t("loading") : t("loadMore")}
        </Button>
      )}
    </section>
  );
}

function FederatedItem({ item, locale }: { item: FederationSearchItem; locale: string }) {
  const t = useTranslations("FederatedSearch");
  const url = safeUrl(item.url);
  return (
    <li className="flex flex-col gap-1.5 break-words border-b border-border py-4 last:border-0">
      <span className="self-start rounded-full border border-border px-2.5 py-0.5 font-mono text-[11px] text-muted">
        {t("source", { source: item.source })}
      </span>
      <h3 className="font-serif text-lg" lang={item.locale}>
        {url ? (
          <a href={url} target="_blank" rel="noopener noreferrer nofollow ugc">
            {item.title}
          </a>
        ) : (
          item.title
        )}
      </h3>
      {item.excerpt && <p className="text-sm text-muted" lang={item.locale}>{item.excerpt}</p>}
      <p className="text-[13px] text-muted">
        {[item.space.title, item.author_display_name && t("by", { author: item.author_display_name }), formatDate(item.published_at, locale)]
          .filter(Boolean)
          .join(" · ")}
      </p>
    </li>
  );
}
