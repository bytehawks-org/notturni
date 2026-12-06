import { ApiClientError } from "@/lib/api";
import type { BlogRole } from "@/lib/types";

/** Readable error message for the tabs of the dashboard blog page.
 * `fallback` (already translated by the caller, for example `tc("unexpectedError")`) covers
 * errors that have no backend message (network errors, and so on). By default it stays
 * the historical Italian text, for callers that pass no fallback. */
export function errorMessage(err: unknown, fallback = "Errore imprevisto."): string {
  return err instanceof ApiClientError ? err.message : fallback;
}

/** Maps `BlogRole` to a key in `BlogAdmin.roles` (messages/{it,en}.json). The two
 * naming schemes differ only for `co_autore`/`co-author`. */
const ROLE_MESSAGE_KEYS: Record<BlogRole, string> = {
  autore: "author",
  co_autore: "co-author",
  revisore: "reviewer",
  mediatore: "mediator",
};

export function roleMessageKey(role: BlogRole): string {
  return ROLE_MESSAGE_KEYS[role] ?? role;
}
