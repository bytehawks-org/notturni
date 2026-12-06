"use client";

import { createContext, useContext } from "react";

/** CSP nonce of the current request (generated in proxy.ts, read by a
 * Server Component via headers() and passed down here). It is needed by
 * client components that inject their own <Script> (for example the Turnstile widget in
 * CommentsSection.tsx). script-src uses 'strict-dynamic', which without a nonce
 * would ignore the per-host allowlist and block the script. */
const NonceContext = createContext<string | null>(null);

export function NonceProvider({ nonce, children }: { nonce: string | null; children: React.ReactNode }) {
  return <NonceContext.Provider value={nonce}>{children}</NonceContext.Provider>;
}

export function useNonce(): string | null {
  return useContext(NonceContext);
}
