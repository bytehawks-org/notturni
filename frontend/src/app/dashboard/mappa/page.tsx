"use client";

import { useLocale, useTranslations } from "next-intl";
import Link from "next/link";
import { useEffect, useMemo, useState } from "react";

import { useSiteFlags } from "@/components/SiteConfigProvider";
import { KnowledgeGraph, NODE_COLOR } from "@/components/graph/KnowledgeGraph";
import { Alert } from "@/components/ui/Alert";
import { Toggle } from "@/components/ui/Controls";
import { Input } from "@/components/ui/Field";
import { FilterChip } from "@/components/ui/Pill";
import { EmptyState, SkeletonRows } from "@/components/ui/States";
import { ApiClientError, api } from "@/lib/api";
import { usePrimaryBlogSlug } from "@/lib/primary-blog-client";
import { useAuth } from "@/lib/auth-context";
import { formatDate } from "@/lib/format";
import { spaceHref } from "@/lib/site";
import { PLATFORM_ADMIN_ROLES, type GraphData, type GraphEdge, type GraphNode } from "@/lib/types";

type Layer = "blog" | "tag" | "category" | "link";
const LAYERS: Layer[] = ["blog", "tag", "category", "link"];

/** Link map: the content of your own Spaces as a graph. It shows posts, Spaces, tags, categories, and the links
 * between posts (in the text or as `[[pagina]]`). Clicking a node shows its links. The search dims the
 * rest. The list view is the accessible alternative to the graph. Administrators also get the map
 * of everything public on the platform. */
export default function GraphPage() {
  const { user, authFetch } = useAuth();
  const primarySlug = usePrimaryBlogSlug();
  const t = useTranslations("GraphPage");
  const tc = useTranslations("Common");
  const locale = useLocale();
  const isAdmin = !!user && PLATFORM_ADMIN_ROLES.includes(user.platform_role);
  // In solo mode the scope stays personal: the "whole platform" toggle is not shown.
  const { isSolo } = useSiteFlags();
  const showPlatformToggle = isAdmin && !isSolo;

  const [scope, setScope] = useState<"mine" | "platform">("mine");
  const [drafts, setDrafts] = useState(false);
  const [layers, setLayers] = useState<Record<Layer, boolean>>({ blog: true, tag: true, category: true, link: true });
  const [onlyConnected, setOnlyConnected] = useState(false);
  const [blogFilter, setBlogFilter] = useState("");
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [view, setView] = useState<"graph" | "list">("graph");
  const [error, setError] = useState<string | null>(null);

  // The result carries the parameters it was requested with. «in caricamento» (loading) = they do not match the current ones
  const requestKey = `${scope}|${drafts}`;
  const [loaded, setLoaded] = useState<{ key: string; data: GraphData } | null>(null);
  useEffect(() => {
    let cancelled = false;
    authFetch((token) => api.graph.get(token, { scope, drafts }))
      .then((data) => {
        if (!cancelled) {
          setLoaded({ key: requestKey, data });
          setError(null);
        }
      })
      .catch((err) => !cancelled && setError(err instanceof ApiClientError ? err.message : tc("unexpectedError")));
    return () => {
      cancelled = true;
    };
  }, [authFetch, scope, drafts, requestKey, tc]);
  const data = loaded && loaded.key === requestKey ? loaded.data : null;

  const blogs = useMemo(() => (data?.nodes ?? []).filter((n) => n.type === "blog"), [data]);

  // Client-side filters: Space, layers, connected only
  const { nodes, edges } = useMemo(() => {
    if (!data) return { nodes: [] as GraphNode[], edges: [] as GraphEdge[] };
    const keepPost = (n: GraphNode) => !blogFilter || n.blog === blogFilter;
    let ns = data.nodes.filter((n) => {
      if (n.type === "post") return keepPost(n);
      if (n.type === "blog") return layers.blog && (!blogFilter || n.slug === blogFilter);
      return layers[n.type];
    });
    const ids = new Set(ns.map((n) => n.id));
    let es = data.edges.filter((e) => ids.has(e.source) && ids.has(e.target) && (e.type !== "link" || layers.link));
    // Tags and categories that no longer link to anything disappear
    const used = new Set(es.flatMap((e) => [e.source, e.target]));
    ns = ns.filter((n) => (n.type === "tag" || n.type === "category" ? used.has(n.id) : true));
    if (onlyConnected) {
      const connected = new Set(es.filter((e) => e.type !== "in").flatMap((e) => [e.source, e.target]));
      ns = ns.filter((n) => n.type === "blog" || connected.has(n.id));
      const keep = new Set(ns.map((n) => n.id));
      es = es.filter((e) => keep.has(e.source) && keep.has(e.target));
    }
    return { nodes: ns, edges: es };
  }, [data, blogFilter, layers, onlyConnected]);

  const byId = useMemo(() => new Map(nodes.map((n) => [n.id, n])), [nodes]);
  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return null;
    return new Set(nodes.filter((n) => n.label.toLowerCase().includes(q)).map((n) => n.id));
  }, [query, nodes]);
  const degree = useMemo(() => {
    const d = new Map<string, number>();
    for (const e of edges) {
      d.set(e.source, (d.get(e.source) ?? 0) + 1);
      d.set(e.target, (d.get(e.target) ?? 0) + 1);
    }
    return d;
  }, [edges]);
  const selected = selectedId ? (byId.get(selectedId) ?? null) : null;
  const connections = useMemo(() => {
    if (!selected) return [];
    return edges
      .filter((e) => e.source === selected.id || e.target === selected.id)
      .map((e) => ({ edge: e, other: byId.get(e.source === selected.id ? e.target : e.source) }))
      .filter((c): c is { edge: GraphEdge; other: GraphNode } => !!c.other);
  }, [selected, edges, byId]);

  const typeLabel = (type: GraphNode["type"]) => t(`types.${type}`);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="font-serif text-2xl text-foreground">{t("title")}</h1>
          <p className="mt-1 text-sm text-muted">{t("intro")}</p>
        </div>
        <div className="flex items-center gap-2">
          <FilterChip active={view === "graph"} onClick={() => setView("graph")}>
            {t("viewGraph")}
          </FilterChip>
          <FilterChip active={view === "list"} onClick={() => setView("list")}>
            {t("viewList")}
          </FilterChip>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        {LAYERS.map((layer) => (
          <FilterChip key={layer} active={layers[layer]} onClick={() => setLayers((l) => ({ ...l, [layer]: !l[layer] }))}>
            <span aria-hidden="true" className="mr-1.5 inline-block h-2 w-2 rounded-full align-middle" style={{ background: layer === "link" ? "var(--color-primary)" : NODE_COLOR[layer] }} />
            {t(`layers.${layer}`)}
          </FilterChip>
        ))}
        <select
          aria-label={t("space")}
          value={blogFilter}
          onChange={(e) => setBlogFilter(e.target.value)}
          className="rounded-lg border border-border bg-surface px-2.5 py-1.5 text-xs text-foreground"
        >
          <option value="">{t("allSpaces")}</option>
          {blogs.map((b) => (
            <option key={b.id} value={b.slug}>
              {b.label}
            </option>
          ))}
        </select>
        <Input
          type="search"
          aria-label={t("search")}
          placeholder={t("search")}
          className="max-w-[220px] py-1.5 text-xs"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        {matches && <span className="text-xs text-muted">{t("matches", { count: matches.size })}</span>}
      </div>
      {/* Mobile: one box with rules between the items. sm+: one box per item, on one line. */}
      <div className="flex flex-col divide-y divide-border overflow-hidden rounded-xl border border-border bg-surface sm:flex-row sm:gap-3 sm:overflow-visible sm:divide-y-0 sm:border-0 sm:bg-transparent">
        <div className="px-4 py-3 sm:min-w-[220px] sm:flex-1 sm:rounded-xl sm:border sm:border-border sm:bg-surface">
          <Toggle checked={drafts} onChange={setDrafts} label={t("drafts")} disabled={scope === "platform"} />
        </div>
        <div className="px-4 py-3 sm:min-w-[220px] sm:flex-1 sm:rounded-xl sm:border sm:border-border sm:bg-surface">
          <Toggle checked={onlyConnected} onChange={setOnlyConnected} label={t("onlyConnected")} />
        </div>
        {showPlatformToggle && (
          <div className="px-4 py-3 sm:min-w-[220px] sm:flex-1 sm:rounded-xl sm:border sm:border-border sm:bg-surface">
            <Toggle checked={scope === "platform"} onChange={(v) => setScope(v ? "platform" : "mine")} label={t("wholePlatform")} />
          </div>
        )}
      </div>

      {error && <Alert kind="error">{error}</Alert>}
      {data?.truncated && <Alert kind="info">{t("truncated", { count: data.nodes.filter((n) => n.type === "post").length })}</Alert>}

      {!data && !error ? (
        <SkeletonRows rows={6} />
      ) : data && data.nodes.length === 0 ? (
        <EmptyState title={t("emptyTitle")} body={t("emptyBody")} />
      ) : data ? (
        <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_300px]">
          {view === "graph" ? (
            <div className="h-[68vh] min-h-[420px]">
              <KnowledgeGraph
                nodes={nodes}
                edges={edges}
                selectedId={selected?.id ?? null}
                matches={matches}
                onSelect={setSelectedId}
                ariaLabel={t("graphLabel", { nodes: nodes.length, edges: edges.length })}
                labelOf={typeLabel}
              />
            </div>
          ) : (
            <ul className="flex max-h-[68vh] flex-col divide-y divide-border overflow-y-auto rounded-xl border border-border bg-surface">
              {[...nodes]
                .filter((n) => !matches || matches.has(n.id))
                .sort((a, b) => (degree.get(b.id) ?? 0) - (degree.get(a.id) ?? 0) || a.label.localeCompare(b.label))
                .map((n) => (
                  <li key={n.id}>
                    <button
                      type="button"
                      onClick={() => setSelectedId(n.id)}
                      aria-pressed={n.id === selected?.id}
                      className={`flex w-full items-center gap-3 px-4 py-2.5 text-left text-sm hover:bg-background ${n.id === selected?.id ? "bg-background" : ""}`}
                    >
                      <span aria-hidden="true" className="h-2.5 w-2.5 shrink-0 rounded-full" style={{ background: NODE_COLOR[n.type] }} />
                      <span className="min-w-0 flex-1 truncate text-foreground">{n.label}</span>
                      <span className="shrink-0 text-xs text-muted">{typeLabel(n.type)}</span>
                      <span className="w-8 shrink-0 text-right text-xs tabular-nums text-muted">{degree.get(n.id) ?? 0}</span>
                    </button>
                  </li>
                ))}
            </ul>
          )}

          <aside className="flex flex-col gap-3 rounded-xl border border-border bg-surface p-4 text-sm" aria-live="polite">
            {selected ? (
              <>
                <div>
                  <span className="text-[11px] uppercase tracking-[.08em] text-muted">{typeLabel(selected.type)}</span>
                  <h2 className="font-serif text-lg leading-snug text-foreground">{selected.label}</h2>
                  {selected.type === "post" && (
                    <p className="mt-1 text-[12px] text-muted">
                      {selected.blog}
                      {selected.published_at ? ` · ${formatDate(selected.published_at, locale)}` : ` · ${t("draft")}`}
                    </p>
                  )}
                </div>
                <div className="flex flex-wrap gap-3 text-[13px]">
                  {selected.type === "post" && selected.path && selected.published_at && (
                    <Link href={selected.path} className="text-primary no-underline hover:underline" target="_blank">
                      {t("open")} ↗
                    </Link>
                  )}
                  {selected.type === "post" && selected.blog && (
                    <Link href={`/dashboard/blogs/${selected.blog}/posts/${selected.id.slice(5)}`} className="text-primary no-underline hover:underline">
                      {t("edit")}
                    </Link>
                  )}
                  {selected.type === "blog" && (
                    <>
                      <Link href={spaceHref(selected.slug ?? "", "", primarySlug)} className="text-primary no-underline hover:underline" target="_blank">
                        {t("open")} ↗
                      </Link>
                      <Link href={`/dashboard/blogs/${selected.slug}`} className="text-primary no-underline hover:underline">
                        {t("manage")}
                      </Link>
                    </>
                  )}
                  {selected.type === "tag" && (
                    <Link href={`/tag/${selected.tag}`} className="text-primary no-underline hover:underline" target="_blank">
                      {t("open")} ↗
                    </Link>
                  )}
                </div>
                <div>
                  <h3 className="mb-1 text-[11px] uppercase tracking-[.08em] text-muted">{t("connections", { count: connections.length })}</h3>
                  {connections.length === 0 ? (
                    <p className="text-muted">{t("noConnections")}</p>
                  ) : (
                    <ul className="flex max-h-[34vh] flex-col gap-0.5 overflow-y-auto">
                      {connections.map(({ edge, other }, i) => (
                        <li key={i}>
                          <button type="button" onClick={() => setSelectedId(other.id)} className="flex w-full items-center gap-2 rounded px-1.5 py-1 text-left hover:bg-background">
                            <span aria-hidden="true" className="h-2 w-2 shrink-0 rounded-full" style={{ background: NODE_COLOR[other.type] }} />
                            <span className="min-w-0 flex-1 truncate text-foreground">{other.label}</span>
                            <span className="shrink-0 text-[11px] text-muted">
                              {edge.type === "link" ? (edge.source === selected.id ? t("linksTo") : t("linkedFrom")) : typeLabel(other.type)}
                            </span>
                          </button>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              </>
            ) : (
              <p className="text-muted">{t("pick")}</p>
            )}
            <div className="mt-auto border-t border-border pt-3 text-[12px] text-muted">
              {t("counts", { nodes: nodes.length, edges: edges.length })}
              <ul className="mt-2 flex flex-wrap gap-x-3 gap-y-1">
                {(["blog", "post", "tag", "category"] as const).map((type) => (
                  <li key={type} className="flex items-center gap-1.5">
                    <span aria-hidden="true" className="h-2 w-2 rounded-full" style={{ background: NODE_COLOR[type] }} />
                    {typeLabel(type)}
                  </li>
                ))}
                <li className="flex items-center gap-1.5">
                  <span aria-hidden="true" className="h-0.5 w-4 bg-primary" />
                  {t("layers.link")}
                </li>
                <li className="flex items-center gap-1.5">
                  <span aria-hidden="true" className="w-4 border-t border-dashed border-muted" />
                  {t("layers.imageTag")}
                </li>
              </ul>
            </div>
          </aside>
        </div>
      ) : null}
    </div>
  );
}
