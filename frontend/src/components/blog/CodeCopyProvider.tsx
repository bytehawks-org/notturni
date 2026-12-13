"use client";

import { useEffect } from "react";

const COPIED_RESET_MS = 2000;

/** "Copy" button on the code blocks and on the inline code of public posts.
 * It uses the same global event delegation as `LightboxProvider`, for the same reason:
 * the post content arrives through `dangerouslySetInnerHTML` (lib/markdown.ts), so there
 * are no React handlers per block. The button and the text to copy (`data-copy-text`) are
 * already in the server-rendered markup. This component handles only the click-to-clipboard
 * and the visual feedback (`data-copied`, styled in globals.css). It mounts once at the
 * root (app/layout.tsx), like LightboxProvider. */
export function CodeCopyProvider() {
  useEffect(() => {
    function onClick(event: MouseEvent) {
      const target = event.target as HTMLElement | null;
      const button = target?.closest<HTMLElement>(".code-copy-button");
      if (!button) return;
      const text = button.getAttribute("data-copy-text") ?? "";
      const copyLabel = button.getAttribute("data-label-copy") ?? button.textContent ?? "";
      const copiedLabel = button.getAttribute("data-label-copied") ?? copyLabel;
      navigator.clipboard
        .writeText(text)
        .then(() => {
          // an icon-only button (inline code) keeps its icons: CSS switches them on data-copied
          const iconOnly = button.hasAttribute("data-icon-only");
          const setLabel = (label: string) => {
            if (iconOnly) {
              button.setAttribute("aria-label", label);
              button.setAttribute("title", label);
            } else {
              button.textContent = label;
            }
          };
          button.setAttribute("data-copied", "true");
          setLabel(copiedLabel);
          window.setTimeout(() => {
            button.removeAttribute("data-copied");
            setLabel(copyLabel);
          }, COPIED_RESET_MS);
        })
        .catch(() => undefined);
    }
    document.addEventListener("click", onClick);
    return () => document.removeEventListener("click", onClick);
  }, []);

  return null;
}
