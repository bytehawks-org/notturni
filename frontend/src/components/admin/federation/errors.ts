"use client";

import { useTranslations } from "next-intl";
import { useCallback } from "react";

import { ApiClientError } from "@/lib/api";

/** Translates the error codes of the federation routes. Unknown codes show the API detail. */
export function useFederationError(): (err: unknown) => string {
  const t = useTranslations("AdminFederation.errors");
  const tc = useTranslations("Common");
  return useCallback(
    (err: unknown) => {
      if (!(err instanceof ApiClientError)) return tc("unexpectedError");
      // Rate limits answer 429 with or without a code: the status decides.
      if (err.status === 429) return t("rate_limited");
      if (!err.code || !t.has(err.code)) return err.message;
      // `peer_refused` carries the code of the remote instance only inside the detail.
      const reason = /: ([a-z_]+)\.$/.exec(err.message)?.[1] ?? "-";
      return t(err.code, { reason });
    },
    [t, tc]
  );
}
