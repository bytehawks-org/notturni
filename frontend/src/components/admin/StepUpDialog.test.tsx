import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { StepUpDialogHost } from "@/components/admin/StepUpDialog";
import { api } from "@/lib/api";
import { resetStepUp, stepUpToken } from "@/lib/step-up";
import { renderWithIntl } from "@/test/render";

// The real API client runs against a fake `fetch`.
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({ authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("access")) }),
}));

interface Call {
  path: string;
  method: string;
  stepUp: string | undefined;
  body: Record<string, unknown> | undefined;
}

type Answer = [number, unknown];

const required: Answer = [403, { detail: "synthetic step-up required", code: "step_up_required" }];
const granted: Answer = [200, { step_up_token: "synthetic-step-up", expires_in: 300 }];
const ok: Answer = [200, { ok: true }];

let calls: Call[] = [];
let stepUpAnswers: Answer[] = [];
/** Answer of the protected routes: by default, accept only the granted token. */
let route: (call: Call) => Answer;

const stepUpCalls = () => calls.filter((c) => c.path === "/api/v1/admin/step-up");
const routeCalls = () => calls.filter((c) => c.path !== "/api/v1/admin/step-up");

beforeEach(() => {
  calls = [];
  stepUpAnswers = [granted];
  route = (call) => (call.stepUp === "synthetic-step-up" ? ok : required);
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    const call: Call = {
      path: new URL(url, "http://localhost").pathname,
      method: init.method ?? "GET",
      stepUp: (init.headers as Record<string, string>)["X-Noct-Step-Up"],
      body: init.body ? JSON.parse(init.body as string) : undefined,
    };
    calls.push(call);
    const [status, data] = call.path === "/api/v1/admin/step-up" ? stepUpAnswers.shift()! : route(call);
    return new Response(JSON.stringify(data), { status, headers: { "content-type": "application/json" } });
  });
});

afterEach(() => {
  act(() => resetStepUp());
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

/** Starts a protected call and returns its outcome without an unhandled rejection. */
function start(call: () => Promise<unknown> = () => api.admin.deleteSsoSettings("access", "github")) {
  return call().then(
    (value) => ({ value, error: undefined }),
    (error: unknown) => ({ value: undefined, error })
  );
}

async function confirm(password = "synthetic-password") {
  await screen.findByRole("dialog");
  type("Current password", password);
  click("Confirm");
}

describe("step-up flow", () => {
  it("opens the dialog on the 403 marker, then retries once with the token", async () => {
    renderWithIntl(<StepUpDialogHost />);
    const outcome = start();
    await confirm();
    expect((await outcome).error).toBeUndefined();
    expect(routeCalls().map((c) => c.stepUp)).toEqual([undefined, "synthetic-step-up"]);
    expect(stepUpCalls()[0].body).toEqual({ password: "synthetic-password" });
    expect(stepUpCalls()[0].stepUp).toBeUndefined();
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("stores nothing in the browser and never logs the secrets", async () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem");
    const logs = (["log", "info", "warn", "error", "debug"] as const).map((m) => vi.spyOn(console, m));
    renderWithIntl(<StepUpDialogHost />);
    const outcome = start();
    await confirm();
    await outcome;
    expect(setItem).not.toHaveBeenCalled();
    expect(localStorage.length + sessionStorage.length).toBe(0);
    expect(document.cookie).not.toContain("synthetic");
    expect(JSON.stringify(logs.flatMap((log) => log.mock.calls))).not.toContain("synthetic");
  });

  it("reuses the token, then drops it when it expires", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    renderWithIntl(<StepUpDialogHost />);
    const first = start();
    await confirm();
    await first;
    await api.admin.deleteSmtpSettings("access");
    expect(stepUpCalls()).toHaveLength(1);
    act(() => void vi.advanceTimersByTime(300_000));
    expect(stepUpToken()).toBeNull();
    void start();
    await screen.findByRole("dialog");
    expect(routeCalls().at(-1)?.stepUp).toBeUndefined();
    expect(screen.getByLabelText("Current password")).toHaveValue("");
  });

  it("drops the token and cancels the dialog when the user changes", async () => {
    renderWithIntl(<StepUpDialogHost />);
    const first = start();
    await confirm();
    await first;
    act(() => resetStepUp());
    expect(stepUpToken()).toBeNull();
    const second = start();
    await screen.findByRole("dialog");
    act(() => resetStepUp());
    expect((await second).error).toMatchObject({ status: 403, code: "step_up_required" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("returns the original error on cancel, without a retry", async () => {
    renderWithIntl(<StepUpDialogHost />);
    const outcome = start();
    await screen.findByRole("dialog");
    type("Current password", "synthetic-password");
    click("Cancel");
    expect((await outcome).error).toMatchObject({ status: 403, code: "step_up_required" });
    expect(routeCalls()).toHaveLength(1);
    expect(stepUpCalls()).toHaveLength(0);
  });

  it("does not loop when the retry is refused too", async () => {
    route = () => required;
    renderWithIntl(<StepUpDialogHost />);
    const outcome = start();
    await confirm();
    expect((await outcome).error).toMatchObject({ code: "step_up_required" });
    expect(routeCalls()).toHaveLength(2);
    expect(stepUpToken()).toBeNull();
  });

  it("shares one dialog between concurrent calls", async () => {
    renderWithIntl(<StepUpDialogHost />);
    const both = Promise.all([start(), start(() => api.admin.deleteBackupSettings("access"))]);
    await waitFor(() => expect(routeCalls()).toHaveLength(2));
    await confirm();
    expect((await both).map((o) => o.error)).toEqual([undefined, undefined]);
    expect(stepUpCalls()).toHaveLength(1);
    expect(routeCalls()).toHaveLength(4);
  });

  it("ignores other 403 errors", async () => {
    route = () => [403, { detail: "synthetic forbidden" }];
    renderWithIntl(<StepUpDialogHost />);
    expect((await start()).error).toMatchObject({ status: 403, message: "synthetic forbidden" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it.each([
    [400, "step_up_failed", "Wrong password or code."],
    [403, "step_up_no_password", /has no password/],
    [403, "step_up_factor_unavailable", /auth_mfa module is disabled/],
    [429, undefined, /Too many attempts/],
  ] as const)("shows the %s %s error and clears the password", async (status, code, text) => {
    stepUpAnswers = [[status, { detail: "synthetic", code }]];
    renderWithIntl(<StepUpDialogHost />);
    void start();
    await confirm("synthetic-wrong");
    expect(await screen.findByText(text)).toBeInTheDocument();
    expect(screen.getByLabelText("Current password")).toHaveValue("");
    expect(routeCalls()).toHaveLength(1);
  });

  it("asks for the emailed code after a 202, resends it and clears it after a failure", async () => {
    const codeRequired: Answer = [202, { code_required: true, method: "email" }];
    stepUpAnswers = [codeRequired, codeRequired, [400, { detail: "synthetic", code: "step_up_failed" }], granted];
    renderWithIntl(<StepUpDialogHost />);
    const outcome = start();
    await confirm();
    expect(await screen.findByText(/We sent a code/)).toBeInTheDocument();
    click("Send a new code");
    await waitFor(() => expect(stepUpCalls()).toHaveLength(2));
    await waitFor(() => expect(screen.getByRole("button", { name: "Send a new code" })).toBeEnabled());

    type("Verification code", "000000");
    click("Confirm");
    expect(await screen.findByText("Wrong password or code.")).toBeInTheDocument();
    expect(screen.getByLabelText("Verification code")).toHaveValue("");
    expect(screen.getByLabelText("Current password")).toHaveValue("");

    type("Current password", "synthetic-password");
    type("Verification code", " 123456 ");
    click("Confirm");
    expect((await outcome).error).toBeUndefined();
    expect(stepUpCalls().map((c) => c.body?.code)).toEqual([undefined, undefined, "000000", "123456"]);
    expect(stepUpCalls()[3].body?.password).toBe("synthetic-password");
  });

  it("asks for the authenticator code without a resend action", async () => {
    stepUpAnswers = [[202, { code_required: true, method: "totp" }]];
    renderWithIntl(<StepUpDialogHost />);
    void start();
    await confirm();
    expect(await screen.findByText(/authenticator app/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Send a new code" })).toBeNull();
  });
});

describe("protected routes", () => {
  const smtp = { host: "smtp.example.com", port: 587, security: "starttls" as const, user: null, from: "a@example.com" };

  it.each<[string, () => Promise<unknown>]>([
    ["save SMTP", () => api.admin.saveSmtpSettings("access", smtp)],
    ["delete SMTP", () => api.admin.deleteSmtpSettings("access")],
    ["test SMTP", () => api.admin.testSmtpSettings("access", smtp)],
    ["save storage", () => api.admin.saveStorageSettings("access", {} as never)],
    ["delete storage", () => api.admin.deleteStorageSettings("access")],
    ["test storage", () => api.admin.testStorageSettings("access", { access_key_id: "foo" } as never)],
    ["save backup", () => api.admin.saveBackupSettings("access", {} as never)],
    ["delete backup", () => api.admin.deleteBackupSettings("access")],
    ["test backup", () => api.admin.testBackupSettings("access", { bucket: "foo" } as never)],
    ["save SSO", () => api.admin.saveSsoSettings("access", "github", { client_id: "foo" })],
    ["delete SSO", () => api.admin.deleteSsoSettings("access", "github")],
    ["change a user", () => api.admin.updateUser("access", "u1", { platform_role: "super_admin" })],
    ["reset a password", () => api.admin.resetUserPassword("access", "u1")],
    ["save Turnstile", () => api.admin.saveTurnstileSettings("access", {} as never)],
    ["delete Turnstile", () => api.admin.deleteTurnstileSettings("access")],
    ["change the platform config", () => api.admin.updateConfig("access", { max_blogs_per_user: 7 })],
    ["deactivate an owner", () => api.admin.blogAction("access", "b1", "deactivate_owner", "synthetic note")],
    ["set up TOTP", () => api.auth.totpSetup("access")],
    ["confirm TOTP", () => api.auth.totpConfirm("access", "000000")],
    ["set up email MFA", () => api.auth.emailSetup("access")],
    ["confirm email MFA", () => api.auth.emailConfirm("access", "000000")],
  ])("%s asks and retries with the same body", async (_name, call) => {
    renderWithIntl(<StepUpDialogHost />);
    const outcome = start(call);
    await confirm();
    expect((await outcome).error).toBeUndefined();
    const [first, second] = routeCalls();
    expect(second).toEqual({ ...first, stepUp: "synthetic-step-up" });
  });

  it("sends the token to no unprotected route (tenant SMTP, reads, saved-settings tests)", async () => {
    renderWithIntl(<StepUpDialogHost />);
    const outcome = start();
    await confirm();
    await outcome;
    calls = [];
    route = () => ok;
    await api.newsletter.mySmtp.save("access", smtp);
    await api.newsletter.blogSmtp("foo").remove("access");
    await api.newsletter.mySmtp.test("access", smtp);
    await api.admin.getSmtpSettings("access");
    await api.admin.testSmtpSettings("access", {});
    await api.admin.blogAction("access", "b1", "suspend", "synthetic note");
    await api.auth.disableMfa("access");
    await api.admin.getConfig("access");
    expect(calls).toHaveLength(8);
    expect(calls.filter((c) => c.stepUp !== undefined)).toEqual([]);
  });

  it("does not open the dialog for tenant SMTP", async () => {
    route = () => required;
    renderWithIntl(<StepUpDialogHost />);
    expect((await start(() => api.newsletter.mySmtp.save("access", smtp))).error).toMatchObject({ status: 403 });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
