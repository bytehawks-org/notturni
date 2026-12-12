"use client";

import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";

import { exampleTag } from "@/components/snippets/SnippetManager";
import { useToast } from "@/components/ui/Toast";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { SnippetDef } from "@/lib/types";

/** Snippets usable in the Space (module `snippets`), in the post editor: each tag can be copied and
 * pasted in the text. It shows nothing if the module is off. */
export function SnippetsPanel({ blogSlug }: { blogSlug: string }) {
  const { authFetch } = useAuth();
  const t = useTranslations("Snippets");
  const notify = useToast();
  const [list, setList] = useState<SnippetDef[]>([]);

  useEffect(() => {
    let cancelled = false;
    authFetch((token) => api.snippets.list(token, blogSlug))
      .then((c) => {
        if (!cancelled) setList([...(c.space ?? []), ...c.platform, ...c.base]);
      })
      .catch(() => {
        /* module off or no access: no panel */
      });
    return () => {
      cancelled = true;
    };
  }, [authFetch, blogSlug]);

  if (list.length === 0) return null;

  async function copy(tag: string) {
    try {
      await navigator.clipboard.writeText(tag);
      notify(t("copied", { tag }));
    } catch {
      /* clipboard not available */
    }
  }

  return (
    <details className="rounded-lg border border-border p-3 text-sm">
      <summary className="cursor-pointer font-medium text-foreground">{t("panelTitle")}</summary>
      <p className="mt-2 text-[12px] text-muted">{t("panelHelp")}</p>
      <ul className="mt-2 flex flex-col gap-1.5">
        {list.map((def) => (
          <li key={`${def.scope}-${def.name}`}>
            <button
              type="button"
              className="w-full rounded px-1 py-0.5 text-left hover:bg-surface"
              onClick={() => copy(exampleTag(def))}
              title={t("copy")}
            >
              <span className="font-mono text-[12px] text-foreground">{exampleTag(def)}</span>
              {def.description && <span className="block text-[12px] text-muted">{def.description}</span>}
            </button>
          </li>
        ))}
      </ul>
    </details>
  );
}
