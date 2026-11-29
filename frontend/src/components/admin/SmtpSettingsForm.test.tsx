import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AdminSmtpCard, SMTP_REREAD_DELAY_MS } from "@/components/admin/SmtpSettingsForm";
import type { AdminSmtpSettings } from "@/lib/types";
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
  getSmtpSettings: vi.fn(),
  saveSmtpSettings: vi.fn(),
  testSmtpSettings: vi.fn(),
  deleteSmtpSettings: vi.fn(),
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

function view(changes: Partial<AdminSmtpSettings> = {}): AdminSmtpSettings {
  return {
    source: "web",
    host: "smtp.example.com",
    port: 587,
    security: "starttls",
    user: "mailer",
    from: "no-reply@example.com",
    password_set: true,
    insecure: false,
    can_save: true,
    problem: null,
    updated_at: "2026-01-01T10:00:00Z",
    ...changes,
  };
}

async function renderCard() {
  renderWithIntl(<AdminSmtpCard />);
  await screen.findByLabelText("Host");
}

const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

beforeEach(() => {
  auth.role = "super_admin";
  api.getSmtpSettings.mockReset().mockResolvedValue(view());
  api.saveSmtpSettings.mockReset().mockResolvedValue(view());
  api.testSmtpSettings.mockReset().mockResolvedValue({ ok: true, error: null });
  api.deleteSmtpSettings.mockReset().mockResolvedValue(undefined);
});

afterEach(() => vi.useRealTimers());

describe("AdminSmtpCard", () => {
  it.each(["admin", "user"])("renders nothing and calls nothing for role %s", (role) => {
    auth.role = role;
    const { container } = renderWithIntl(<AdminSmtpCard />);
    expect(container).toBeEmptyDOMElement();
    expect(api.getSmtpSettings).not.toHaveBeenCalled();
  });

  it("never prefills the password and shows that one is set", async () => {
    await renderCard();
    expect(screen.getByLabelText("Password")).toHaveValue("");
    expect(screen.getByText(/A password is set\./)).toBeInTheDocument();
    expect(screen.getByText("Saved from the web")).toBeInTheDocument();
  });

  it.each([
    ["env", "From environment"],
    ["none", "Not configured"],
  ] as const)("shows source %s without a reset action", async (source, badge) => {
    api.getSmtpSettings.mockResolvedValue(view({ source }));
    await renderCard();
    expect(screen.getByText(badge)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Return to environment values" })).toBeNull();
  });

  it("omits an unchanged password", async () => {
    await renderCard();
    type("Port", "2525");
    click("Save SMTP settings");
    await waitFor(() => expect(api.saveSmtpSettings).toHaveBeenCalledTimes(1));
    const body = api.saveSmtpSettings.mock.calls[0][1];
    expect(body).not.toHaveProperty("password");
    expect(body.port).toBe(2525);
  });

  it("sends a typed password and then empties the field", async () => {
    await renderCard();
    type("Password", "synthetic-secret");
    click("Save SMTP settings");
    await waitFor(() => expect(screen.getByLabelText("Password")).toHaveValue(""));
    expect(api.saveSmtpSettings.mock.calls[0][1].password).toBe("synthetic-secret");
    expect(JSON.stringify([{ ...localStorage }, { ...sessionStorage }])).not.toContain("synthetic-secret");
  });

  it("sends null to remove the password", async () => {
    await renderCard();
    fireEvent.click(screen.getByLabelText("Remove the password"));
    click("Save SMTP settings");
    await waitFor(() => expect(api.saveSmtpSettings).toHaveBeenCalledTimes(1));
    expect(api.saveSmtpSettings.mock.calls[0][1].password).toBeNull();
  });

  it("tests the saved settings with an empty body, the form values when edited", async () => {
    await renderCard();
    click("Send test email");
    await screen.findByText("Test email sent.");
    expect(api.testSmtpSettings.mock.calls[0][1]).toEqual({});

    api.testSmtpSettings.mockResolvedValue({ ok: false, error: "auth" });
    type("Host", "relay.example.com");
    click("Send test email");
    await screen.findByText("Test failed: authentication refused.");
    expect(api.testSmtpSettings.mock.calls[1][1]).toMatchObject({ host: "relay.example.com" });
    expect(api.saveSmtpSettings).not.toHaveBeenCalled();
  });

  it("shows the API error", async () => {
    const { ApiClientError } = await import("@/lib/api");
    api.saveSmtpSettings.mockRejectedValue(new ApiClientError(400, "synthetic API error"));
    await renderCard();
    click("Save SMTP settings");
    expect(await screen.findByText("synthetic API error")).toBeInTheDocument();
  });

  it("explains a missing secrets key and blocks saving", async () => {
    api.getSmtpSettings.mockResolvedValue(view({ can_save: false, problem: "secrets_unreadable" }));
    await renderCard();
    expect(screen.getByText(/NOCT_SECRETS_KEY/)).toBeInTheDocument();
    expect(screen.getByText(/saved password cannot be read/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save SMTP settings" })).toBeDisabled();
  });

  it("returns to the environment only after confirmation, then reads again", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await renderCard();
    api.getSmtpSettings.mockResolvedValue(view({ source: "env", host: "env.example.com" }));
    click("Return to environment values");
    expect(api.deleteSmtpSettings).not.toHaveBeenCalled();
    fireEvent.change(screen.getByPlaceholderText("smtp.example.com"), { target: { value: "smtp.example.com" } });
    fireEvent.click(screen.getAllByRole("button", { name: "Return to environment values" }).at(-1)!);
    await screen.findByText("From environment");
    expect(api.deleteSmtpSettings).toHaveBeenCalledTimes(1);
    expect(screen.getByLabelText("Host")).toHaveValue("env.example.com");
    const reads = api.getSmtpSettings.mock.calls.length;
    await act(() => vi.advanceTimersByTimeAsync(SMTP_REREAD_DELAY_MS));
    expect(api.getSmtpSettings).toHaveBeenCalledTimes(reads + 1);
  });

  it("keeps pending edits when reading again after a save", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await renderCard();
    click("Save SMTP settings");
    await waitFor(() => expect(screen.getByRole("button", { name: "Save SMTP settings" })).toBeEnabled());
    type("Host", "typing.example.com");
    await act(() => vi.advanceTimersByTimeAsync(SMTP_REREAD_DELAY_MS));
    expect(api.getSmtpSettings).toHaveBeenCalledTimes(2);
    expect(screen.getByLabelText("Host")).toHaveValue("typing.example.com");
  });
});
