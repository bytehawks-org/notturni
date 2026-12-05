"use client";

import { useEffect } from "react";

import { apiUrl } from "@/lib/site";

const READ_DELAY_MS = 8000;

/** Mockup 5a "Reads". After a few seconds on the page, it sends `POST
 * /posts/{id}/read` with `sendBeacon`. It sets no cookie and uses no identifier.
 * The backend only adds +1 for the day. It does nothing if the tab closes
 * before the delay. */
export function ReadBeacon({ postId }: { postId: string }) {
  useEffect(() => {
    const timer = window.setTimeout(() => {
      const url = `${apiUrl()}/api/v1/posts/${postId}/read`;
      try {
        if (!navigator.sendBeacon || !navigator.sendBeacon(url)) {
          void fetch(url, { method: "POST", keepalive: true }).catch(() => undefined);
        }
      } catch {
        // No feedback. The count is best-effort.
      }
    }, READ_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [postId]);
  return null;
}
