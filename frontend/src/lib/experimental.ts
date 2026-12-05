"use client";

import { useEffect, useState } from "react";

import { api } from "./api";

/** Experimental features enabled on the instance (`GET /config`). Until the response arrives, or if it
 * fails, the list is empty: the UI offers only what is always available. */
export function useExperimentalFeatures(): string[] {
  const [features, setFeatures] = useState<string[]>([]);
  useEffect(() => {
    let cancelled = false;
    api.config
      .get()
      .then((config) => {
        if (!cancelled) setFeatures(config.experimental_features ?? []);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);
  return features;
}
