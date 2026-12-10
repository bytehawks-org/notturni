import type { InstanceConfig } from "./types";

/** What the API asks of an anonymous caller for content that exists but is gated. Mirrors `requires` in the
 * `401 access_required` body; only `login` exists today. */
export type AccessRequirement = "login";

/** The API answered `401 access_required`: the content exists, but the caller must satisfy `requires`.
 * Pages treat it as a state to render (a gate), never as an error. */
export class AccessRequiredError extends Error {
  requires: AccessRequirement;
  constructor(requires: AccessRequirement = "login") {
    super("Accesso richiesto.");
    this.name = "AccessRequiredError";
    this.requires = requires;
  }
}

/** `true` when `res` is a `401` with `code: "access_required"`. Any other response, including another 401, is
 * `false`. The body is read from a clone. */
export async function isAccessRequired(res: Response): Promise<boolean> {
  if (res.status !== 401) return false;
  const body: unknown = await res
    .clone()
    .json()
    .catch(() => null);
  return typeof body === "object" && body !== null && (body as { code?: unknown }).code === "access_required";
}

/** Throws `AccessRequiredError` when `res` is a `401 access_required`; otherwise does nothing. */
export async function throwIfAccessRequired(res: Response): Promise<void> {
  if (await isAccessRequired(res)) throw new AccessRequiredError("login");
}

/** Only a same-site path is a valid return target after login. Rejects control characters (the URL parser strips
 * TAB and newline, so `/\t/evil.example` would become `//evil.example`), backslashes and `//`, then checks that
 * the value still resolves to the same origin. Returns the path, query and hash, or `null`. */
export function safeNextPath(value: string | null | undefined): string | null {
  if (!value || !value.startsWith("/") || value.startsWith("//")) return null;
  if (/[\u0000-\u001F\u007F\\]/.test(value)) return null;
  const base = "http://same-site.invalid";
  try {
    const url = new URL(value, base);
    if (url.origin !== base) return null;
    return `${url.pathname}${url.search}${url.hash}`;
  } catch {
    return null;
  }
}

/** A visitor can create an account from `/register`: in `solo` only when reader sign-up is on, in
 * `platform` when registration is open (an invitation-only instance gives no public sign-up link). */
export function canSignUp(config: Pick<InstanceConfig, "deployment_mode" | "registration_mode" | "reader_signup_enabled">): boolean {
  return config.deployment_mode === "solo" ? config.reader_signup_enabled === true : config.registration_mode === "open";
}
