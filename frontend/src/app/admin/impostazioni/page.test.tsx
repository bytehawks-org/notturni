import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import PlatformSettingsPage from "@/app/admin/impostazioni/page";
import { renderWithIntl } from "@/test/render";
import type { PlatformConfig } from "@/lib/types";

const flags = vi.hoisted(() => ({ isSolo: true, subdomainsEnabled: false }));
vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteFlags: () => flags }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { platform_role: "super_admin" },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));

const api = vi.hoisted(() => ({
  getConfig: vi.fn(),
  updateConfig: vi.fn(),
  getSmtpSettings: vi.fn(),
  getStorageSettings: vi.fn(),
  getTurnstileSettings: vi.fn(),
  getSsoSettings: vi.fn(),
  getBackupSettings: vi.fn(),
}));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: { admin: api },
}));

function makeConfig(): PlatformConfig {
  return {
    default_locale: "it",
    registration_mode: "open",
    sso_providers: [],
    sso_configured: [],
    mfa_required_for_admins: false,
    reserved_blog_names: ["staff"],
    reserved_builtin: ["admin"],
    moderation_threshold: 0.8,
    max_blogs_per_user: 3,
    anonymous_comments_allowed: false,
    audit_retention_days: 90,
    audit_archive_retention_days: 365,
    footer_column1_markdown: "",
    footer_column2_markdown: "",
    footer_column3_markdown: "",
    footer_bottom_bar_markdown: "",
    interests: [{ key: "music", translations: { en: "Music" } }],
    max_blog_storage_mb: 0,
    verification_gold_identifiers: [],
    verification_silver_identifiers: [],
    verification_blue_domains: [],
    updated_at: null,
    infrastructure: {
      deployment_mode: "solo",
      instance_fqdn: "example.com",
      storage_backend: "localstorage",
      s3_endpoint_url: null,
      moderation_service: false,
      smtp: true,
      captcha: true,
      nats: false,
      redis: false,
      subdomains_enabled: false,
      worker_inline: true,
      local_storage_public_url: null,
      modules: ["pages"],
      bus: "memory",
      cache: "memory",
    },
  } as unknown as PlatformConfig;
}

/** Changes a footer field so the Save button becomes enabled, then clicks it. */
async function editFooterAndSave() {
  fireEvent.change(screen.getByLabelText(/Column 1/), { target: { value: "Nuovo testo" } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(api.updateConfig).toHaveBeenCalledTimes(1));
  return api.updateConfig.mock.calls[0][1] as Record<string, unknown>;
}

beforeEach(() => {
  flags.isSolo = true;
  api.getConfig.mockReset().mockImplementation(async () => makeConfig());
  api.updateConfig.mockReset().mockImplementation(async () => makeConfig());
  api.getSmtpSettings.mockReset().mockResolvedValue({
    source: "none",
    host: null,
    port: null,
    security: null,
    user: null,
    from: null,
    password_set: false,
    insecure: false,
    can_save: true,
    problem: null,
    updated_at: null,
  });
  api.getStorageSettings.mockReset().mockResolvedValue({
    source: "env",
    backend: "localstorage",
    endpoint_url: null,
    region: null,
    access_key_id: null,
    public_url: "https://example.com/storage",
    bucket_avatars: "avatars",
    bucket_content: "content",
    bucket_audit: "audit",
    secret_set: false,
    can_save: true,
    applied: true,
    objects_present: false,
    problem: null,
    updated_at: null,
    warnings: [],
  });
  const section = { source: "none", secret_set: false, problem: null, updated_at: null };
  const flagsOk = { can_save: true, module_enabled: true };
  api.getTurnstileSettings.mockReset().mockResolvedValue({ ...section, ...flagsOk, site_key: null });
  api.getSsoSettings.mockReset().mockResolvedValue({ ...flagsOk, providers: [] });
  api.getBackupSettings.mockReset().mockResolvedValue({
    ...section,
    ...flagsOk,
    bucket: null,
    endpoint_url: null,
    region: null,
    access_key_id: null,
    contains_personal_data: true,
    notice: "synthetic notice",
  });
});

describe("PlatformSettingsPage in solo", () => {
  it("hides the reserved-names editor and the interests editor", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.queryByText("Reserved space names")).toBeNull();
    expect(screen.queryByPlaceholderText("name")).toBeNull();
    expect(screen.queryByText("User interests")).toBeNull();
    expect(screen.queryByText("staff")).toBeNull();
  });

  it("keeps the footer fields", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.getByLabelText(/Column 1/)).toBeInTheDocument();
    expect(screen.getByLabelText(/Column 2/)).toBeInTheDocument();
    expect(screen.getByLabelText(/Column 3/)).toBeInTheDocument();
  });

  it("shows the SMTP card", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    expect(await screen.findByLabelText("Host")).toBeInTheDocument();
  });

  it("shows the storage card", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    expect(await screen.findByLabelText("Endpoint URL")).toBeInTheDocument();
  });

  it("shows the Turnstile, SSO and backup cards", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    expect(await screen.findByLabelText("Site key")).toBeInTheDocument();
    expect(await screen.findByText(/outside the EU/)).toBeInTheDocument();
    expect(await screen.findByText("synthetic notice")).toBeInTheDocument();
  });

  it("hides the verification card", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.queryByText("Verification")).toBeNull();
  });

  it("omits the verification_* fields from the PATCH body", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    const body = await editFooterAndSave();
    expect(body).not.toHaveProperty("verification_gold_identifiers");
    expect(body).not.toHaveProperty("verification_silver_identifiers");
    expect(body).not.toHaveProperty("verification_blue_domains");
  });

  it("omits reserved_blog_names from the PATCH body", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    const body = await editFooterAndSave();
    expect(body).not.toHaveProperty("reserved_blog_names");
    expect(body.footer_column1_markdown).toBe("Nuovo testo");
  });
});

describe("PlatformSettingsPage reader sign-up switch", () => {
  it("solo: toggle on sends reader_signup_enabled with the members-visibility warning", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.getByText(/members-only content/)).toBeInTheDocument();
    expect(screen.queryByText(/An SMTP server is required/)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Reader sign-up" }));
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(api.updateConfig).toHaveBeenCalledTimes(1));
    expect(api.updateConfig.mock.calls[0][1].reader_signup_enabled).toBe(true);
  });

  it("solo without SMTP: switch disabled and hint shown", async () => {
    api.getConfig.mockImplementation(async () => {
      const c = makeConfig();
      c.infrastructure.smtp = false;
      return c;
    });
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.getByText(/An SMTP server is required/)).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Reader sign-up" })).toBeDisabled();
  });

  it("solo without a captcha secret: switch disabled and hint shown", async () => {
    api.getConfig.mockImplementation(async () => {
      const c = makeConfig();
      c.infrastructure.captcha = false;
      return c;
    });
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.getByText(/A captcha is required/)).toBeInTheDocument();
    expect(screen.queryByText(/An SMTP server is required/)).not.toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Reader sign-up" })).toBeDisabled();
  });

  it("platform: no switch and no field in the body", async () => {
    flags.isSolo = false;
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.queryByRole("switch", { name: "Reader sign-up" })).not.toBeInTheDocument();
    const body = await editFooterAndSave();
    expect(body).not.toHaveProperty("reader_signup_enabled");
  });
});

describe("PlatformSettingsPage in platform", () => {
  beforeEach(() => {
    flags.isSolo = false;
  });

  it("shows the reserved-names editor and the interests editor", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.getByText("Reserved space names")).toBeInTheDocument();
    expect(screen.getByPlaceholderText("name")).toBeInTheDocument();
    expect(screen.getByText("User interests")).toBeInTheDocument();
    expect(screen.getByText("Footer")).toBeInTheDocument();
  });

  it("shows the SMTP card", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    expect(await screen.findByLabelText("Host")).toBeInTheDocument();
  });

  it("shows the storage card", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    expect(await screen.findByLabelText("Endpoint URL")).toBeInTheDocument();
  });

  it("shows the Turnstile, SSO and backup cards", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    expect(await screen.findByLabelText("Site key")).toBeInTheDocument();
    expect(await screen.findByText(/outside the EU/)).toBeInTheDocument();
    expect(await screen.findByText("synthetic notice")).toBeInTheDocument();
  });

  it("shows the captcha label in the infrastructure panel", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.getByText("Captcha", { selector: "dt" })).toBeInTheDocument();
  });

  it("shows the verification card", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.getByText("Verification")).toBeInTheDocument();
  });

  it("sends the verification_* fields in the PATCH body", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    const body = await editFooterAndSave();
    expect(body).toHaveProperty("verification_gold_identifiers");
    expect(body).toHaveProperty("verification_blue_domains");
  });

  it("sends reserved_blog_names in the PATCH body", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    const body = await editFooterAndSave();
    expect(body.reserved_blog_names).toEqual(["staff"]);
  });
});

describe("PlatformSettingsPage audit retention", () => {
  it("sends both retention values in the PATCH body", async () => {
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    fireEvent.change(screen.getByLabelText("Audit archive retention (days)"), { target: { value: "180" } });
    const body = await editFooterAndSave();
    expect(body.audit_retention_days).toBe(90);
    expect(body.audit_archive_retention_days).toBe(180);
  });

  it("locks a value set by the environment and names the variable", async () => {
    api.getConfig.mockReset().mockImplementation(async () => ({
      ...makeConfig(),
      audit_archive_retention_from_env: true,
    }));
    renderWithIntl(<PlatformSettingsPage />);
    await screen.findByText("Footer");
    expect(screen.getByLabelText("Audit archive retention (days)")).toBeDisabled();
    expect(screen.getByLabelText("Audit log retention (days)")).not.toBeDisabled();
    expect(screen.getByText(/Set by NOCT_AUDIT_ARCHIVE_RETENTION_DAYS/)).toBeInTheDocument();
  });
});
