"use client";

import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";

import { renderMermaidSvg } from "@/lib/mermaid-client";

const DEBOUNCE_MS = 400;

/** Live preview of the Mermaid block under the cursor in the editor. It draws the diagram a moment after the last
 * keystroke and shows the Mermaid error when the source is not valid yet. */
export function MermaidPreview({ source }: { source: string }) {
  const t = useTranslations("RichTextEditor");
  const [svg, setSvg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const empty = !source.trim();

  useEffect(() => {
    if (empty) return;
    let cancelled = false;
    const timer = window.setTimeout(() => {
      renderMermaidSvg(source)
        .then((out) => {
          if (cancelled) return;
          setSvg(out);
          setError(null);
        })
        .catch((err: unknown) => {
          if (cancelled) return;
          setError(err instanceof Error ? err.message : String(err));
        });
    }, DEBOUNCE_MS);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [source, empty]);

  return (
    <div className="flex flex-col gap-2 border-b border-border bg-surface px-3 py-3" aria-live="polite">
      <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("mermaidPreview")}</span>
      {!empty && error && <p className="text-xs text-danger">{t("mermaidError", { message: error.split("\n")[0] })}</p>}
      {!empty && svg && (
        // SVG from Mermaid with securityLevel "strict" (lib/mermaid-client.ts)
        <div className="max-h-[360px] overflow-auto text-center [&_svg]:inline-block [&_svg]:h-auto [&_svg]:max-w-full" dangerouslySetInnerHTML={{ __html: svg }} />
      )}
      {(empty || (!svg && !error)) && <p className="text-xs text-muted">{t("mermaidEmpty")}</p>}
    </div>
  );
}
