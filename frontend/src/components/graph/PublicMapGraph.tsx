"use client";

import { useTranslations } from "next-intl";
import Link from "next/link";
import { useState } from "react";

import { KnowledgeGraph } from "@/components/graph/KnowledgeGraph";
import type { GraphData, GraphNode } from "@/lib/types";

/** Mappa pubblica di uno Spazio: il grafo a forze con il riquadro del nodo selezionato. I dati arrivano dal
 * server (`getPublicBlogGraph`), quindi il componente non fa richieste proprie. */
export function PublicMapGraph({ graph }: { graph: GraphData }) {
  const t = useTranslations("PublicMapPage");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const selected: GraphNode | null = graph.nodes.find((n) => n.id === selectedId) ?? null;

  return (
    <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_280px]">
      <div className="h-[68vh] min-h-[420px]">
        <KnowledgeGraph
          nodes={graph.nodes}
          edges={graph.edges}
          selectedId={selectedId}
          matches={null}
          onSelect={setSelectedId}
          ariaLabel={t("graphLabel", { nodes: graph.nodes.length, edges: graph.edges.length })}
          labelOf={(type) => t(`types.${type}`)}
        />
      </div>
      <aside className="flex flex-col gap-2 rounded-xl border border-border bg-surface p-4 text-sm">
        {selected ? (
          <>
            <span className="font-mono text-[11px] uppercase tracking-[.06em] text-muted">{t(`types.${selected.type}`)}</span>
            <p className="font-serif text-[17px] text-foreground">{selected.label}</p>
            {selected.path && (
              <Link href={selected.path} className="text-primary no-underline hover:underline">
                {t("open")} →
              </Link>
            )}
          </>
        ) : (
          <p className="text-muted">{t("subtitle", { nodes: graph.nodes.length, edges: graph.edges.length })}</p>
        )}
      </aside>
    </div>
  );
}
