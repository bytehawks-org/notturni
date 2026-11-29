import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AdminBackupCard } from "@/components/admin/BackupSettingsForm";
import { SETTINGS_REREAD_DELAY_MS } from "@/components/admin/SecretSettingsForm";
import { AdminSsoCard } from "@/components/admin/SsoSettingsForm";
import { AdminTurnstileCard } from "@/components/admin/TurnstileSettingsForm";
import type { AdminBackupSettings, AdminSsoSettings, AdminTurnstileSettings } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const auth = vi.hoisted(() => ({ role: "super_admin" }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { platform_role: auth.role },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));

const api = vi.hoisted(() => ({
  getTurnstileSettings: vi.fn(),
  saveTurnstileSettings: vi.fn(),
  deleteTurnstileSettings: vi.fn(),
  getSsoSettings: vi.fn(),
  saveSsoSettings: vi.fn(),
  deleteSsoSettings: vi.fn(),
  getBackupSettings: vi.fn(),
  saveBackupSettings: vi.fn(),
  deleteBackupSettings: vi.fn(),
  testBackupSettings: vi.fn(),
}));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {
    constructor(
      public status: number,
      message: string
    ) {
      super(message);
    }
  },
  api: { admin: api },
}));

const state = { source: "web", secret_set: true, problem: null, updated_at: null } as const;
const flags = { can_save: true, module_enabled: true };

const turnstile = (changes: Partial<AdminTurnstileSettings> = {}): AdminTurnstileSettings => ({
  ...state,
  ...flags,
  site_key: "foo-site",
  ...changes,
});
const sso = (): AdminSsoSettings => ({
  ...flags,
  providers: [
    { ...state, provider: "google", client_id: "foo-google" },
    { ...state, source: "none", secret_set: false, provider: "github", client_id: null },
  ],
});
const backup = (changes: Partial<AdminBackupSettings> = {}): AdminBackupSettings => ({
  ...state,
  ...flags,
  bucket: "dumps",
  endpoint_url: "https://s3.example.com",
  region: null,
  access_key_id: "foo",
  contains_personal_data: true,
  notice: "synthetic notice",
  ...changes,
});

const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
/** Types the confirmation text and presses the dialog button. */
function confirm(text: string, name: string) {
  fireEvent.change(screen.getByPlaceholderText(text), { target: { value: text } });
  fireEvent.click(screen.getAllByRole("button", { name }).at(-1)!);
}

beforeEach(() => {
  auth.role = "super_admin";
  for (const fn of Object.values(api)) fn.mockReset().mockResolvedValue(undefined);
  api.getTurnstileSettings.mockResolvedValue(turnstile());
  api.saveTurnstileSettings.mockResolvedValue(turnstile());
  api.getSsoSettings.mockResolvedValue(sso());
  api.saveSsoSettings.mockResolvedValue(sso());
  api.getBackupSettings.mockResolvedValue(backup());
  api.saveBackupSettings.mockResolvedValue(backup());
  api.testBackupSettings.mockResolvedValue({ ok: true, error: null, contains_personal_data: true, notice: "n" });
});

afterEach(() => vi.useRealTimers());

describe.each(["amministratore", "utente"])("integration settings for role %s", (role) => {
  it("renders nothing and calls nothing", () => {
    auth.role = role;
    const { container } = renderWithIntl(
      <>
        <AdminTurnstileCard />
        <AdminSsoCard />
        <AdminBackupCard />
      </>
    );
    expect(container).toBeEmptyDOMElement();
    for (const fn of Object.values(api)) expect(fn).not.toHaveBeenCalled();
  });
});

describe("AdminTurnstileCard", () => {
  it("never prefills the secret, omits it when empty and sends it when typed", async () => {
    renderWithIntl(<AdminTurnstileCard />);
    expect(await screen.findByLabelText("Secret key")).toHaveValue("");
    expect(screen.getByText("Saved from the web")).toBeInTheDocument();
    click("Save Turnstile keys");
    await waitFor(() => expect(api.saveTurnstileSettings).toHaveBeenCalledTimes(1));
    expect(api.saveTurnstileSettings.mock.calls[0][1]).toEqual({ site_key: "foo-site" });

    await waitFor(() => expect(screen.getByRole("button", { name: "Save Turnstile keys" })).toBeEnabled());
    type("Secret key", "synthetic-secret");
    click("Save Turnstile keys");
    await waitFor(() => expect(screen.getByLabelText("Secret key")).toHaveValue(""));
    expect(api.saveTurnstileSettings.mock.calls[1][1].secret_key).toBe("synthetic-secret");
  });

  it("returns to the environment only after confirmation, then reads again", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    renderWithIntl(<AdminTurnstileCard />);
    await screen.findByLabelText("Site key");
    api.getTurnstileSettings.mockResolvedValue(turnstile({ source: "env", site_key: "env-site" }));
    click("Return to environment");
    expect(api.deleteTurnstileSettings).not.toHaveBeenCalled();
    confirm("turnstile", "Return to environment");
    await screen.findByText("From environment");
    expect(screen.getByLabelText("Site key")).toHaveValue("env-site");
    expect(screen.getByText(/It is not copied/)).toBeInTheDocument();
    const reads = api.getTurnstileSettings.mock.calls.length;
    await act(() => vi.advanceTimersByTimeAsync(SETTINGS_REREAD_DELAY_MS));
    expect(api.getTurnstileSettings).toHaveBeenCalledTimes(reads + 1);
  });

  it("reports the section flags, blocks saving without a key and shows API errors", async () => {
    api.getTurnstileSettings.mockResolvedValue(turnstile({ can_save: false, module_enabled: false, problem: "secrets_unreadable" }));
    renderWithIntl(<AdminTurnstileCard />);
    await screen.findByLabelText("Site key");
    expect(screen.getByText(/NOCT_SECRETS_KEY/)).toBeInTheDocument();
    expect(screen.getByText(/comments module is disabled/)).toBeInTheDocument();
    expect(screen.getByText(/settings reset turnstile/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save Turnstile keys" })).toBeDisabled();
  });
});

describe("AdminSsoCard", () => {
  it("shows redirect URL, privacy note and source, and saves one provider only", async () => {
    renderWithIntl(<AdminSsoCard />);
    const google = within(await screen.findByRole("region", { name: "Google" }));
    const github = within(screen.getByRole("region", { name: "GitHub" }));
    expect(screen.getByText(/outside the EU/)).toBeInTheDocument();
    expect(google.getByText(/\/api\/v1\/auth\/sso\/google\/callback/)).toBeInTheDocument();
    expect(github.getByText("Not configured")).toBeInTheDocument();
    expect(github.queryByRole("button", { name: "Return to environment" })).toBeNull();
    expect(google.getByLabelText("Client secret")).toHaveValue("");

    fireEvent.change(google.getByLabelText("Client ID"), { target: { value: "unsaved" } });
    fireEvent.change(github.getByLabelText("Client ID"), { target: { value: "foo-github" } });
    fireEvent.change(github.getByLabelText("Client secret"), { target: { value: "synthetic-secret" } });
    fireEvent.click(github.getByRole("button", { name: "Save GitHub credentials" }));
    await waitFor(() => expect(github.getByLabelText("Client secret")).toHaveValue(""));
    expect(api.saveSsoSettings).toHaveBeenCalledWith("tok", "github", { client_id: "foo-github", client_secret: "synthetic-secret" });
    expect(google.getByLabelText("Client ID")).toHaveValue("unsaved");
  });

  it("returns one provider to the environment after confirmation", async () => {
    renderWithIntl(<AdminSsoCard />);
    const google = within(await screen.findByRole("region", { name: "Google" }));
    fireEvent.click(google.getByRole("button", { name: "Return to environment" }));
    expect(api.deleteSsoSettings).not.toHaveBeenCalled();
    confirm("google", "Return to environment");
    await waitFor(() => expect(api.deleteSsoSettings).toHaveBeenCalledWith("tok", "google"));
  });
});

describe("AdminBackupCard", () => {
  it("shows the notice and saves only after confirmation, without an empty secret", async () => {
    renderWithIntl(<AdminBackupCard />);
    expect(await screen.findByLabelText("Backup secret access key")).toHaveValue("");
    expect(screen.getByText("synthetic notice")).toBeInTheDocument();
    click("Save backup destination");
    expect(screen.getByText(/contain all the personal data/)).toBeInTheDocument();
    click("Keep it");
    expect(api.saveBackupSettings).not.toHaveBeenCalled();
    click("Save backup destination");
    confirm("backup", "Save backup destination");
    await waitFor(() => expect(api.saveBackupSettings).toHaveBeenCalledTimes(1));
    expect(api.saveBackupSettings.mock.calls[0][1]).toEqual({
      bucket: "dumps",
      endpoint_url: "https://s3.example.com",
      region: null,
      access_key_id: "foo",
    });
  });

  it("tests the settings in use with an empty body, the form values when edited", async () => {
    renderWithIntl(<AdminBackupCard />);
    await screen.findByLabelText("Backup bucket");
    click("Test destination");
    await screen.findByText("Destination test passed.");
    expect(api.testBackupSettings.mock.calls[0][1]).toEqual({});

    api.testBackupSettings.mockResolvedValue({ ok: false, error: "write", contains_personal_data: true, notice: "n" });
    type("Backup secret access key", "synthetic-secret");
    click("Test destination");
    await screen.findByText(/write failed/);
    expect(api.testBackupSettings.mock.calls[1][1]).toMatchObject({ bucket: "dumps", secret_access_key: "synthetic-secret" });
    expect(api.saveBackupSettings).not.toHaveBeenCalled();
  });

  it("keeps the typed values and shows the API message when a save fails", async () => {
    const { ApiClientError } = await import("@/lib/api");
    api.saveBackupSettings.mockRejectedValue(new ApiClientError(400, "synthetic API error"));
    renderWithIntl(<AdminBackupCard />);
    await screen.findByLabelText("Backup bucket");
    type("Backup bucket", "content");
    click("Save backup destination");
    confirm("backup", "Save backup destination");
    expect(await screen.findByText("synthetic API error")).toBeInTheDocument();
    expect(screen.getByLabelText("Backup bucket")).toHaveValue("content");
  });
});
