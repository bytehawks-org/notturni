/** Generator for the first-run wizard: pure function, answers in, `.env` text and Helm `values.yaml` text out.
 * It prints placeholders only (`<generate>` ...), never real secrets, and changes nothing at runtime. */

export interface SetupAnswers {
  mode: "solo" | "platform";
  storage: "local" | "s3" | "garage";
  cache: "none" | "redis";
  smtp: "none" | "host" | "relay";
  subdomains: boolean;
  moderation: boolean;
  nats: boolean;
  /** Public host of the instance (`ingress.host`, `NOCT_INSTANCE_FQDN`). Empty = example.com placeholder. */
  host: string;
  /** Optional upstream smarthost for the relay branch. Emitted only when set. */
  relayHost: string;
  /** Optional alias host names, raw user input (comma, space or newline separated). Parsed by `parseAliases`;
   * only the valid ones reach `ingress.aliases` in the Helm output. */
  aliases: string;
  /** Platform only: list this platform in the public directory (`NOCT_DIRECTORY_REGISTER`, default off). */
  directoryRegister: boolean;
  /** Platform only, with `directoryRegister`: at most DIRECTORY_DESCRIPTION_MAX characters. Empty = not emitted. */
  directoryDescription: string;
  /** Platform only, with `directoryRegister`: comma separated language tags, at most DIRECTORY_LANGUAGES_MAX. */
  directoryLanguages: string;
}

export const DIRECTORY_DESCRIPTION_MAX = 300;
export const DIRECTORY_LANGUAGES_MAX = 10;

export const SOLO_DEFAULTS: SetupAnswers = {
  mode: "solo",
  storage: "local",
  cache: "none",
  smtp: "none",
  subdomains: false,
  moderation: false,
  nats: false,
  host: "",
  relayHost: "",
  aliases: "",
  directoryRegister: false,
  directoryDescription: "",
  directoryLanguages: "",
};

export const PLATFORM_DEFAULTS: SetupAnswers = {
  mode: "platform",
  storage: "s3",
  cache: "redis",
  smtp: "host",
  subdomains: true,
  moderation: true,
  nats: true,
  host: "",
  relayHost: "",
  aliases: "",
  directoryRegister: false,
  directoryDescription: "",
  directoryLanguages: "",
};

/** Modules enabled without the optional `image_moderation` (same list as `.env.example`). */
export const BASE_MODULES = [
  "link_preview", "gdpr", "auth_mfa", "auth_sso", "pages", "backup", "comments", "discovery", "fragments",
  "git_sync", "graph", "import", "export", "interests", "legal", "newsletter", "notes", "publications", "reports", "taxonomy", "wiki",
  "branding", "custom_domains", "custom_fields", "snippets", "layouts",
];

export function modulesFor(answers: SetupAnswers): string[] {
  return answers.moderation ? [...BASE_MODULES, "image_moderation"] : BASE_MODULES;
}

const hostOf = (a: Pick<SetupAnswers, "host">) => a.host.trim() || "example.com";

/** DNS host name, lowercase: labels of 1-63 characters, no leading or trailing hyphen, at most 253 characters. */
const HOST_NAME = /^(?=.{1,253}$)[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)*$/;

export interface AliasParse {
  /** Accepted alias host names: lowercase, unique, in input order. */
  valid: string[];
  /** Input items refused: invalid host names, the canonical host, and the Garage S3 host. */
  rejected: string[];
}

/** Parses the raw alias input. Items are split on comma, space or newline, trimmed and lowercased; empty items
 * and duplicates are dropped. The canonical host and, with Garage, the S3 host are refused, because the chart
 * fails to render when an alias repeats them. */
export function parseAliases(raw: string, a: Pick<SetupAnswers, "host" | "storage">): AliasParse {
  const canonical = hostOf(a).toLowerCase();
  const s3Host = a.storage === "garage" ? `s3.${canonical}` : "";
  const valid: string[] = [];
  const rejected: string[] = [];
  for (const item of raw.split(/[\s,]+/).map((x) => x.trim().toLowerCase()).filter(Boolean)) {
    if (valid.includes(item) || rejected.includes(item)) continue;
    if (item === canonical || item === s3Host || !HOST_NAME.test(item)) rejected.push(item);
    else valid.push(item);
  }
  return { valid, rejected };
}

/** Language tags as the backend reads them: trimmed, no empty items, at most DIRECTORY_LANGUAGES_MAX.
 * Empty string = not emitted. */
const languagesOf = (a: SetupAnswers) =>
  a.directoryLanguages
    .split(",")
    .map((tag) => tag.trim())
    .filter(Boolean)
    .slice(0, DIRECTORY_LANGUAGES_MAX)
    .join(",");

/** Trimmed description, at most DIRECTORY_DESCRIPTION_MAX characters. Empty string = not emitted. */
const descriptionOf = (a: SetupAnswers) => a.directoryDescription.trim().slice(0, DIRECTORY_DESCRIPTION_MAX);

/** Directory variables of a platform. Solo has none. The opt-in is always written, so the choice is visible. */
function directoryEnv(a: SetupAnswers): string[] {
  if (a.mode !== "platform") return [];
  const l = [`NOCT_DIRECTORY_REGISTER=${a.directoryRegister}`];
  if (a.directoryRegister) {
    const description = descriptionOf(a);
    if (description) l.push(`NOCT_DIRECTORY_DESCRIPTION=${description}`);
    const languages = languagesOf(a);
    if (languages) l.push(`NOCT_DIRECTORY_LANGUAGES=${languages}`);
  }
  return l;
}

export function generateEnv(a: SetupAnswers): string {
  const host = hostOf(a);
  const l: string[] = [
    `NOCT_DEPLOYMENT_MODE=${a.mode}`,
    `NOCT_INSTANCE_FQDN=${host}`,
    `NOCT_SUBDOMAINS_ENABLED=${a.subdomains}`,
    `NOCT_MODULES=${modulesFor(a).join(",")}`,
  ];
  if (a.storage === "local") {
    l.push("NOCT_STORAGE_BACKEND=localstorage", `NOCT_LOCAL_STORAGE_PUBLIC_URL=https://${host}/storage`);
  } else if (a.storage === "garage") {
    l.push(
      "NOCT_STORAGE_BACKEND=s3",
      "NOCT_S3_ENDPOINT_URL=http://garage:3900",
      `NOCT_S3_PUBLIC_URL=https://s3.${host}`,
      "NOCT_S3_REGION=garage",
      "NOCT_S3_ACCESS_KEY_ID=<generate>",
      "NOCT_S3_SECRET_ACCESS_KEY=<generate>",
      "NOCT_GARAGE_RPC_SECRET=<generate>",
      "NOCT_GARAGE_ADMIN_TOKEN=<generate>",
    );
  } else {
    l.push(
      "NOCT_STORAGE_BACKEND=s3",
      "NOCT_S3_ENDPOINT_URL=<s3-endpoint-url>",
      "NOCT_S3_PUBLIC_URL=<s3-public-url>",
      "NOCT_S3_REGION=<region>",
      "NOCT_S3_ACCESS_KEY_ID=<generate>",
      "NOCT_S3_SECRET_ACCESS_KEY=<generate>",
    );
  }
  // The backend reads NOCT_REDIS_URL, or NOCT_REDIS_HOST/PORT/DB (the Helm chart sets the latter).
  l.push(a.cache === "redis" ? "NOCT_REDIS_URL=redis://redis:6379/0" : "# NOCT_REDIS_URL=  (in-memory cache)");
  if (a.nats) l.push("NOCT_NATS_URL=nats://nats:4222");
  else l.push("NOCT_NATS_URL=", "NOCT_WORKER_INLINE=true");
  if (a.smtp === "host") {
    l.push("NOCT_SMTP_HOST=<smtp-host>", "NOCT_SMTP_PORT=587", "NOCT_SMTP_USE_TLS=true", "NOCT_SMTP_USER=<user>", "NOCT_SMTP_PASSWORD=<generate>");
  } else if (a.smtp === "relay") {
    // smtp-relay runs only under its compose profile; without it the host name does not resolve.
    l.push(
      "# The smtp-relay service starts only with: podman compose --profile mail-relay up -d",
      "NOCT_SMTP_HOST=smtp-relay",
      "NOCT_SMTP_PORT=587",
      "NOCT_SMTP_USE_TLS=false",
    );
    if (a.relayHost.trim()) l.push(`NOCT_SMTP_RELAY_HOST=${a.relayHost.trim()}`);
    l.push("NOCT_SMTP_RELAY_USERNAME=<user>", "NOCT_SMTP_RELAY_PASSWORD=<generate>");
  } else {
    l.push("NOCT_SMTP_HOST=");
  }
  l.push(a.moderation ? "NOCT_MODERATION_SERVICE_URL=http://moderation:8100" : "NOCT_MODERATION_SERVICE_URL=");
  l.push(...directoryEnv(a));
  return l.join("\n") + "\n";
}

/** Helm values matching `helm/notturni/values.yaml`. `modules` is never emitted: the chart default list is the
 * wizard list and `image_moderation` follows `moderation.enabled`. Credentials are never values: they go in the
 * Secret named by `secrets.existingSecret` (keys listed in the comments below). */
export function generateValues(a: SetupAnswers): string {
  const ingress = [`  host: ${hostOf(a)}`];
  // Flow sequence of JSON strings: valid YAML, and only written when there is at least one valid alias.
  const { valid: aliases } = parseAliases(a.aliases, a);
  if (aliases.length) ingress.push(`  aliases: ${JSON.stringify(aliases)}`);
  const l: string[] = [`mode: ${a.mode}`, "", "ingress:", ...ingress];
  if (a.mode === "platform") l.push("", "admin:", "  email: admin@example.com");
  l.push("", "storage:", `  type: ${a.storage === "local" ? "local" : "s3"}`);
  if (a.storage === "s3") {
    l.push("  s3:", "    endpointUrl: <s3-endpoint-url>", "    publicUrl: <s3-public-url>", "    region: <region>");
  } else if (a.storage === "garage") {
    l.push("  s3:", "    garage:", "      enabled: true");
  }
  l.push("", "redis:", `  enabled: ${a.cache === "redis"}`, "", "nats:", `  enabled: ${a.nats}`);
  l.push("", "smtp:");
  if (a.smtp === "host") l.push("  host: <smtp-host>", "  port: 587", "  useTls: true", "  relay:", "    enabled: false");
  else if (a.smtp === "relay") {
    l.push("  relay:", "    enabled: true");
    if (a.relayHost.trim()) l.push(`    host: ${a.relayHost.trim()}`);
  } else l.push("  host: \"\"", "  relay:", "    enabled: false");
  l.push("", "moderation:", `  enabled: ${a.moderation}`, "", "subdomains:", `  enabled: ${a.subdomains}`);
  if (a.mode === "platform") {
    // Strings are quoted as JSON, which is valid YAML: a description may contain quotes or colons.
    l.push("", "federation:", "  directory:", `    register: ${a.directoryRegister}`);
    if (a.directoryRegister) {
      const description = descriptionOf(a);
      if (description) l.push(`    description: ${JSON.stringify(description)}`);
      const languages = languagesOf(a);
      if (languages) l.push(`    languages: ${JSON.stringify(languages)}`);
    }
  }
  l.push("", "secrets:", "  existingSecret: <name-of-your-secret>");
  const keys = ["NOCT_POSTGRES_PASSWORD", "NOCT_JWT_SECRET", "NOCT_REVALIDATE_SECRET"];
  if (a.mode === "platform") keys.push("NOCT_SUPER_ADMIN_PASSWORD");
  // Garage also needs the S3 key pair (the backend uses it) plus its own RPC secret and admin token.
  if (a.storage !== "local") keys.push("NOCT_S3_ACCESS_KEY_ID", "NOCT_S3_SECRET_ACCESS_KEY");
  if (a.storage === "garage") keys.push("NOCT_GARAGE_RPC_SECRET", "NOCT_GARAGE_ADMIN_TOKEN");
  if (a.smtp === "host") keys.push("NOCT_SMTP_USER", "NOCT_SMTP_PASSWORD");
  if (a.smtp === "relay") keys.push("NOCT_SMTP_RELAY_USERNAME", "NOCT_SMTP_RELAY_PASSWORD");
  l.push("", "# Create the Secret above with these keys (never put them in this file):", ...keys.map((k) => `#   ${k}`));
  return l.join("\n") + "\n";
}
