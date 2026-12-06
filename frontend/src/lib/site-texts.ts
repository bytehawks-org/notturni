/** UI texts that administrators can rewrite (`/admin/testi`). The default values stay in the
 * translation files. An override replaces only the string with that key (dotted path, for example
 * `Home.pillars.noAi.title`). The rules are the same as in the backend (`noct_platform::rules`): plain text,
 * without curly or angle brackets, because messages go through an ICU renderer that would otherwise break. */

export interface TextGroup {
  id: "home" | "newsletter";
  namespace: string;
}

/** Allowed groups. They must match `EDITABLE_PREFIXES` in the backend. */
export const TEXT_GROUPS: TextGroup[] = [
  { id: "home", namespace: "Home" },
  { id: "newsletter", namespace: "NewsletterSignup" },
];

export const MAX_TEXT_LENGTH = 2000;

/** Tags allowed per key (as `RICH_TAGS` in the backend). The component provides the renderer for the tag. */
export const RICH_TAGS: Record<string, string[]> = { "NewsletterSignup.consent": ["privacy"] };

type Messages = { [key: string]: Messages | string };

/** `true` if `value` is an acceptable text for `key`: one line, no curly or angle brackets, except the
 * well-formed `RICH_TAGS` tags (opened and closed exactly once, in order). */
export function isPlainText(value: string, key = ""): boolean {
  if (value.length > MAX_TEXT_LENGTH || value.includes("'<") || value.includes("'>")) return false;
  let rest = value;
  for (const tag of RICH_TAGS[key] ?? []) {
    const open = `<${tag}>`;
    const close = `</${tag}>`;
    const o = rest.split(open).length - 1;
    const c = rest.split(close).length - 1;
    const ordered = o === 0 || c === 0 || rest.indexOf(open) < rest.indexOf(close);
    if (o !== c || o > 1 || !ordered) return false;
    rest = rest.split(open).join("").split(close).join("");
  }
  return !/[{}<>\u0000-\u001f\u007f]/.test(rest);
}

/** The editable strings of a group: text leaves without placeholders (a text with `{count}` cannot be
 * rewritten without breaking the message), with their full path. */
export function editableEntries(messages: Messages, namespace: string): { key: string; defaultText: string }[] {
  const out: { key: string; defaultText: string }[] = [];
  const walk = (node: Messages | string, path: string) => {
    if (typeof node === "string") {
      if (isPlainText(node, path)) out.push({ key: path, defaultText: node });
      return;
    }
    for (const [k, v] of Object.entries(node)) walk(v, `${path}.${k}`);
  };
  const root = messages[namespace];
  if (root && typeof root === "object") walk(root, namespace);
  return out;
}

/** Copy of `messages` with the overrides applied. Keys that do not exist, are not text, or are not allowed are ignored.
 * A malformed override must never break a page. */
export function applySiteTexts<T extends object>(messages: T, overrides: Record<string, unknown>): T {
  const prefixes = TEXT_GROUPS.map((g) => `${g.namespace}.`);
  const out = structuredClone(messages) as Messages;
  for (const [key, value] of Object.entries(overrides)) {
    if (typeof value !== "string" || !isPlainText(value, key) || !prefixes.some((p) => key.startsWith(p))) continue;
    const parts = key.split(".");
    const last = parts.pop() as string;
    let node: Messages | string | undefined = out;
    for (const part of parts) node = typeof node === "object" ? node[part] : undefined;
    if (typeof node === "object" && typeof node[last] === "string") node[last] = value;
  }
  return out as T;
}
