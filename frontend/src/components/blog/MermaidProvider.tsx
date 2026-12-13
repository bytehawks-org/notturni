"use client";

import { useEffect } from "react";

import { renderMermaidSvg } from "@/lib/mermaid-client";

const SELECTOR = ".mermaid-diagram";

/** Turns the ```mermaid blocks of the rendered content (lib/markdown.ts) into diagrams. The source stays in the
 * markup as a code block: without JavaScript, or when the diagram is not valid, the reader sees the code. Same global
 * approach as CodeCopyProvider (content from `dangerouslySetInnerHTML`): it mounts once at the root, watches the
 * DOM for content added by client navigation, and draws the diagrams again when the theme changes. */
export function MermaidProvider() {
  useEffect(() => {
    let running = false;
    let again = false;

    async function draw(all: boolean) {
      if (running) {
        again = true;
        return;
      }
      running = true;
      try {
        const blocks = Array.from(document.querySelectorAll<HTMLElement>(SELECTOR)).filter(
          (b) => all || !b.hasAttribute("data-mermaid-state"),
        );
        for (const block of blocks) {
          const source = block.querySelector("code")?.textContent ?? "";
          const pre = block.querySelector("pre");
          let out = block.querySelector<HTMLElement>(".mermaid-svg");
          try {
            const svg = await renderMermaidSvg(source);
            if (!out) {
              out = document.createElement("div");
              out.className = "mermaid-svg";
              block.prepend(out);
            }
            out.innerHTML = svg;
            pre?.setAttribute("hidden", "");
            block.setAttribute("data-mermaid-state", "ok");
          } catch {
            // invalid diagram: keep the source visible
            out?.remove();
            pre?.removeAttribute("hidden");
            block.setAttribute("data-mermaid-state", "error");
          }
        }
      } finally {
        running = false;
        if (again) {
          again = false;
          void draw(false);
        }
      }
    }

    if (document.querySelector(SELECTOR)) void draw(false);
    const content = new MutationObserver((records) => {
      const added = records.some((r) =>
        Array.from(r.addedNodes).some(
          (n) => n instanceof HTMLElement && (n.matches(SELECTOR) || n.querySelector(SELECTOR) !== null),
        ),
      );
      if (added) void draw(false);
    });
    content.observe(document.body, { childList: true, subtree: true });
    const theme = new MutationObserver(() => {
      if (document.querySelector(SELECTOR)) void draw(true);
    });
    theme.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    return () => {
      content.disconnect();
      theme.disconnect();
    };
  }, []);

  return null;
}
