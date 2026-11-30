import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { StepUpDialogHost } from "@/components/admin/StepUpDialog";
import { resetStepUp } from "@/lib/step-up";
import type { FederationKey } from "@/lib/types";
import en from "@/messages/en.json";
import { renderWithIntl } from "@/test/render";

import { KeysCard } from "./KeysCard";

const h = vi.hoisted(() => ({
  authFetch: (fn: (token: string) => Promise<unknown>) => fn("tok"),
}));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => ({ authFetch: h.authFetch }) }));

const BASE = "/api/v1/admin/federation/keys";

const key = (changes: Partial<FederationKey> & Pick<FederationKey, "kid" | "state">): FederationKey => ({
  dns_name: `_nt-${changes.kid}.example.com`,
  txt_value: `v=1; k=${changes.kid}`,
  created_at: "2026-01-01T00:00:00Z",
  not_after: null,
  usable: true,
  ...changes,
});

type Reply = { status: number; body?: unknown };
type Handler = Reply | ((init: RequestInit) => Reply);
let replies: Record<string, Handler>;
let calls: { key: string; body: unknown; headers: Record<string, string> }[];

const ok = (body: unknown, status = 200): Reply => ({ status, body });
const problem = (status: number, code: string, detail = "detail"): Reply => ({ status, body: { code, detail } });
const sent = (k: string) => calls.filter((c) => c.key === k);

beforeEach(() => {
  calls = [];
  replies = {
    [`GET ${BASE}`]: ok([key({ kid: "k1", state: "active" })]),
  };
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    const k = `${init.method ?? "GET"} ${url.slice(url.indexOf("/api/"))}`;
    const headers = (init.headers ?? {}) as Record<string, string>;
    calls.push({ key: k, body: init.body ? JSON.parse(init.body as string) : undefined, headers });
    const found = replies[k];
    if (!found) throw new Error(`unexpected request ${k}`);
    const { status, body } = typeof found === "function" ? found(init) : found;
    return new Response(status === 204 ? null : JSON.stringify(body), {
      status,
      headers: { "content-type": "application/json" },
    });
  });
});

afterEach(() => {
  resetStepUp();
  vi.unstubAllGlobals();
});

function renderCard() {
  return renderWithIntl(
    <>
      <KeysCard />
      <StepUpDialogHost />
    </>
  );
}

/** Answers the step-up prompt with a synthetic password and a token. */
async function confirmStepUp() {
  replies["POST /api/v1/admin/step-up"] = ok({ step_up_token: "proof", expires_in: 60 });
  const dialog = await screen.findByRole("dialog");
  fireEvent.change(within(dialog).getByLabelText("Current password"), { target: { value: "synthetic" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Confirm" }));
}

describe("KeysCard: key states", () => {
  it("shows the TXT name and value of the active and pending keys", async () => {
    replies[`GET ${BASE}`] = ok([
      key({ kid: "k1", state: "active" }),
      key({ kid: "k2", state: "pending" }),
    ]);
    renderCard();
    expect(await screen.findByText("_nt-k2.example.com")).toBeInTheDocument();
    expect(screen.getByText("v=1; k=k2")).toBeInTheDocument();
    expect(screen.getByText("v=1; k=k1")).toBeInTheDocument();
  });

  it("shows only the name and the expiry of a retiring key", async () => {
    replies[`GET ${BASE}`] = ok([key({ kid: "k3", state: "retiring", not_after: "2026-02-01T00:00:00Z" })]);
    renderCard();
    expect(await screen.findByText("_nt-k3.example.com")).toBeInTheDocument();
    expect(screen.queryByText("v=1; k=k3")).toBeNull();
    expect(screen.getByText(/Still trusted\. Remove its TXT record after/)).toBeInTheDocument();
  });

  it("never shows the value of a compromised key", async () => {
    replies[`GET ${BASE}`] = ok([key({ kid: "k4", state: "compromised" })]);
    renderCard();
    expect(await screen.findByText(/This key is erased and never published/)).toBeInTheDocument();
    expect(screen.queryByText("v=1; k=k4")).toBeNull();
  });

  it("warns when the private key cannot be opened", async () => {
    replies[`GET ${BASE}`] = ok([key({ kid: "k1", state: "active", usable: false })]);
    renderCard();
    expect(await screen.findByText(/cannot be used/)).toBeInTheDocument();
  });

  it("offers rotation without a pending key and activation with one", async () => {
    renderCard();
    expect(await screen.findByRole("button", { name: "Start rotation" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check DNS and activate" })).toBeNull();
  });

  it("offers rotation again, and no activation, when the pending key is unusable", async () => {
    replies[`GET ${BASE}`] = ok([key({ kid: "k2", state: "pending", usable: false })]);
    renderCard();
    expect(await screen.findByRole("button", { name: "Start rotation" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check DNS and activate" })).toBeNull();
  });

  it("explains a missing secrets key on 409", async () => {
    replies[`GET ${BASE}`] = problem(409, "conflict");
    renderCard();
    expect(await screen.findByText(/NOCT_SECRETS_KEY/)).toBeInTheDocument();
  });
});

describe("KeysCard: actions", () => {
  it("starts a rotation after step-up and lists the new pending key", async () => {
    let keys = [key({ kid: "k1", state: "active" })];
    replies[`GET ${BASE}`] = () => ok(keys);
    replies[`POST ${BASE}/rotate`] = (init) => {
      if ((init.headers as Record<string, string>)["X-Noct-Step-Up"] !== "proof") return problem(403, "step_up_required");
      keys = [...keys, key({ kid: "k2", state: "pending" })];
      return ok(keys[1], 201);
    };
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Start rotation" }));
    await confirmStepUp();
    expect(await screen.findByText("Key rotation started. Publish the TXT record, then check DNS and activate.")).toBeInTheDocument();
    expect(screen.getByText("_nt-k2.example.com")).toBeInTheDocument();
    expect(sent(`POST ${BASE}/rotate`)).toHaveLength(2);
    expect(sent(`POST ${BASE}/rotate`)[1].headers["X-Noct-Step-Up"]).toBe("proof");
  });

  it("activates the pending key after step-up", async () => {
    replies[`GET ${BASE}`] = ok([key({ kid: "k2", state: "pending" })]);
    replies[`POST ${BASE}/activate`] = (init) =>
      (init.headers as Record<string, string>)["X-Noct-Step-Up"] === "proof"
        ? ok([key({ kid: "k2", state: "active" })])
        : problem(403, "step_up_required");
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Check DNS and activate" }));
    await confirmStepUp();
    expect(await screen.findByText("Key activated. Peers can verify it now.")).toBeInTheDocument();
    expect(sent(`POST ${BASE}/activate`)).toHaveLength(2);
  });

  it.each(["rotation_pending", "too_many_keys", "no_pending_key", "txt_not_visible", "key_unusable", "key_already_compromised", "dns_unavailable"])(
    "translates the %s error code",
    async (code) => {
      replies[`GET ${BASE}`] = ok([key({ kid: "k2", state: "pending" })]);
      replies[`POST ${BASE}/activate`] = problem(409, code);
      renderCard();
      fireEvent.click(await screen.findByRole("button", { name: "Check DNS and activate" }));
      const expected = (en.AdminFederation.errors as Record<string, string>)[code];
      expect(await screen.findByText(expected)).toBeInTheDocument();
    }
  );

  it("shows the rate limit message on 429", async () => {
    replies[`GET ${BASE}`] = ok([key({ kid: "k2", state: "pending" })]);
    replies[`POST ${BASE}/activate`] = problem(429, "rate_limited");
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Check DNS and activate" }));
    expect(await screen.findByText("Too many attempts. Retry in a minute.")).toBeInTheDocument();
  });

  it("explains a 409 without a known code as a missing secrets key", async () => {
    replies[`GET ${BASE}`] = ok([key({ kid: "k2", state: "pending" })]);
    replies[`POST ${BASE}/activate`] = problem(409, "");
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Check DNS and activate" }));
    expect(await screen.findByText(/NOCT_SECRETS_KEY/)).toBeInTheDocument();
  });

  it("compromises only after the kid is typed and shows the replacement steps", async () => {
    replies[`GET ${BASE}`] = ok([key({ kid: "k1", state: "active" })]);
    replies[`POST ${BASE}/compromise`] = (init) =>
      (init.headers as Record<string, string>)["X-Noct-Step-Up"] === "proof"
        ? ok([key({ kid: "k5", state: "active" })])
        : problem(403, "step_up_required");
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Compromise" }));
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText(/This cannot be undone/)).toBeInTheDocument();
    expect(within(dialog).getByText(/up to 1 hour/)).toBeInTheDocument();
    const confirm = within(dialog).getByRole("button", { name: "Compromise key" });
    expect(confirm).toBeDisabled();
    fireEvent.change(within(dialog).getByPlaceholderText("k1"), { target: { value: "k1" } });
    expect(confirm).toBeEnabled();
    fireEvent.click(confirm);
    await confirmStepUp();
    expect(await screen.findByText("Replace the compromised key")).toBeInTheDocument();
    expect(screen.getByText("Remove the TXT record of the compromised key from DNS.")).toBeInTheDocument();
    const panel = screen.getByText("Replace the compromised key").closest("div") as HTMLElement;
    expect(within(panel).getByText("_nt-k5.example.com")).toBeInTheDocument();
    expect(sent(`POST ${BASE}/compromise`)[1].body).toEqual({ kid: "k1" });
  });

  it("sends nothing when the compromise is cancelled", async () => {
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Compromise" }));
    fireEvent.click(screen.getByRole("button", { name: "Keep it" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(sent(`POST ${BASE}/compromise`)).toEqual([]);
  });
});
