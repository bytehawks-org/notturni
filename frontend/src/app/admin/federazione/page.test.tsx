import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import AdminFederationPage from "@/app/admin/federazione/page";
import { StepUpDialogHost } from "@/components/admin/StepUpDialog";
import { resetStepUp } from "@/lib/step-up";
import type { FederationLink, FederationSettings } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({
  role: "super_admin",
  authFetch: (fn: (token: string) => Promise<unknown>) => fn("tok"),
  notify: () => {},
}));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => "foo" }));
vi.mock("@/lib/auth-context", () => {
  const user = { get platform_role() {
    return h.role;
  } };
  return { useAuth: () => ({ user, authFetch: h.authFetch }) };
});
vi.mock("@/components/ui/Toast", () => ({ useToast: () => h.notify }));

const settings = (kind: "solo" | "platform"): FederationSettings => ({
  kind,
  accept_solo_joins: false,
  limits: { max_links: 10, max_platform_links: 6, max_solo_links: 5, max_joins: 3 },
});

const link = (changes: Partial<FederationLink> = {}): FederationLink => ({
  id: "l1",
  peer_fqdn: "peer.example.com",
  direction: "inbound",
  requested_mode: "two_way",
  mode: null,
  peer_kind: "platform",
  state: "pending_in",
  share_out: false,
  share_in: false,
  effective: false,
  downgraded: false,
  delivered: false,
  message: null,
  created_at: "2026-01-01T10:00:00Z",
  expires_at: "2026-01-31T10:00:00Z",
  decided_at: null,
  dnssec: null,
  ...changes,
});

type Reply = { status: number; body?: unknown };
let replies: Record<string, Reply | ((init: RequestInit) => Reply)>;
let calls: { key: string; body: unknown; headers: Record<string, string> }[];

const BASE = "/api/v1/admin/federation";
const ok = (body: unknown, status = 200): Reply => ({ status, body });
const problem = (status: number, code: string, detail = "detail"): Reply => ({ status, body: { code, detail } });
const sent = (key: string) => calls.filter((c) => c.key === key);

beforeEach(() => {
  h.role = "super_admin";
  calls = [];
  replies = {
    [`GET ${BASE}/keys`]: ok([
      { kid: "k1", state: "active", dns_name: "_notturni-federation.example.com", txt_value: "v=1; k=abc", created_at: "2026-01-01T00:00:00Z", not_after: null, usable: true },
    ]),
    [`GET ${BASE}/settings`]: ok(settings("platform")),
    [`GET ${BASE}/links`]: ok([]),
    [`GET ${BASE}/blocks`]: ok([]),
    [`GET ${BASE}/notices`]: ok([]),
  };
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    const key = `${init.method} ${url.slice(url.indexOf("/api/"))}`;
    const headers = init.headers as Record<string, string>;
    calls.push({ key, body: init.body ? JSON.parse(init.body as string) : undefined, headers });
    const found = replies[key];
    if (!found) throw new Error(`unexpected request ${key}`);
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

const ready = () => screen.findByRole("region", { name: "Requests received" });

describe("federation page", () => {
  it("refuses other roles without calling the API", () => {
    h.role = "amministratore";
    renderWithIntl(<AdminFederationPage />);
    expect(screen.getByText("Only a super admin can manage federation.")).toBeInTheDocument();
    expect(calls).toEqual([]);
  });

  it("says when the module is disabled", async () => {
    replies[`GET ${BASE}/settings`] = problem(404, "not_found");
    replies[`GET ${BASE}/keys`] = problem(404, "not_found");
    renderWithIntl(<AdminFederationPage />);
    expect(await screen.findByText("The federation module is not enabled on this installation.")).toBeInTheDocument();
  });

  it("shows the DNS record and copies the TXT value", async () => {
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    renderWithIntl(<AdminFederationPage />);
    expect(await screen.findByText("_notturni-federation.example.com")).toBeInTheDocument();
    expect(screen.getByText(/Publish this TXT record/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Copy TXT value" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("v=1; k=abc"));
  });

  it("explains the missing secrets key on 409", async () => {
    replies[`GET ${BASE}/keys`] = problem(409, "conflict");
    renderWithIntl(<AdminFederationPage />);
    expect(await screen.findByText(/NOCT_SECRETS_KEY/)).toBeInTheDocument();
  });

  it("platform: setting, platform limits and both modes", async () => {
    renderWithIntl(<AdminFederationPage />);
    await ready();
    expect(screen.getByText("Accept joins from solo installations")).toBeInTheDocument();
    expect(screen.getByText("Links with platforms")).toBeInTheDocument();
    expect(screen.queryByText("Platforms joined")).toBeNull();
    expect(screen.getByRole("radio", { name: "Two way" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Send request" })).toBeInTheDocument();
  });

  it("solo: incoming setting, link limit and a request to a platform by default", async () => {
    replies[`GET ${BASE}/settings`] = ok(settings("solo"));
    replies[`POST ${BASE}/links`] = ok(link({ direction: "outbound", state: "pending_out" }), 201);
    renderWithIntl(<AdminFederationPage />);
    await ready();
    expect(screen.getByRole("switch", { name: "Accept requests from other solo installations" })).not.toBeChecked();
    expect(screen.queryByText("Accept joins from solo installations")).toBeNull();
    expect(screen.getByText("Open links, sent and received")).toBeInTheDocument();
    expect(screen.queryByText("Links with platforms")).toBeNull();
    expect(screen.getByRole("radio", { name: "Platform (one way)" })).toBeChecked();
    expect(screen.getByLabelText(/Message/)).toHaveAttribute("maxlength", "500");
    fireEvent.change(screen.getByLabelText("Instance domain (FQDN)"), { target: { value: " peer.example.com " } });
    fireEvent.click(screen.getByRole("button", { name: "Send request" }));
    await waitFor(() => expect(sent(`POST ${BASE}/links`)).toHaveLength(1));
    expect(sent(`POST ${BASE}/links`)[0].body).toEqual({ fqdn: "peer.example.com", mode: "one_way" });
  });

  it("solo: requests a two way link to a solo instance", async () => {
    replies[`GET ${BASE}/settings`] = ok(settings("solo"));
    replies[`POST ${BASE}/links`] = ok(link({ direction: "outbound", state: "pending_out", peer_kind: "solo" }), 201);
    renderWithIntl(<AdminFederationPage />);
    await ready();
    fireEvent.click(screen.getByRole("radio", { name: "Solo (two way)" }));
    expect(screen.getByText(/Each installation can search the content that the other chooses to share/)).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Instance domain (FQDN)"), { target: { value: "peer.example.com" } });
    fireEvent.click(screen.getByRole("button", { name: "Send request" }));
    await waitFor(() => expect(sent(`POST ${BASE}/links`)).toHaveLength(1));
    expect(sent(`POST ${BASE}/links`)[0].body).toEqual({ fqdn: "peer.example.com", mode: "two_way" });
  });

  it("solo: saves the incoming setting", async () => {
    replies[`GET ${BASE}/settings`] = ok(settings("solo"));
    replies[`PATCH ${BASE}/settings`] = ok({ ...settings("solo"), accept_solo_joins: true });
    renderWithIntl(<AdminFederationPage />);
    await ready();
    fireEvent.click(screen.getByRole("switch"));
    await waitFor(() => expect(sent(`PATCH ${BASE}/settings`)[0]?.body).toEqual({ accept_solo_joins: true }));
  });

  it("solo: accepts a received solo request two way only", async () => {
    replies[`GET ${BASE}/settings`] = ok(settings("solo"));
    replies[`GET ${BASE}/links`] = ok([link({ peer_kind: "solo" })]);
    replies[`POST ${BASE}/links/l1/accept`] = ok(link({ state: "active", peer_kind: "solo" }));
    renderWithIntl(<AdminFederationPage />);
    await ready();
    expect(screen.queryByRole("button", { name: "Accept one way only" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Accept two way" }));
    await waitFor(() => expect(sent(`POST ${BASE}/links/l1/accept`)[0]?.body).toEqual({ mode: "two_way" }));
  });

  const SHARING = "GET /api/v1/blogs/foo/federation";
  const sharing = (shared: boolean) => ok({ shared, effective: shared, reason: shared ? null : "not_enabled" });
  const HINT = "Choose sharing in the space settings";

  it("solo: points to the sharing control when a link exists and the primary space is not shared", async () => {
    replies[`GET ${BASE}/settings`] = ok(settings("solo"));
    replies[`GET ${BASE}/links`] = ok([link({ peer_kind: "solo", state: "active" })]);
    replies[SHARING] = sharing(false);
    renderWithIntl(<AdminFederationPage />);
    expect(await screen.findByRole("link", { name: HINT })).toHaveAttribute(
      "href",
      "/dashboard/blogs/foo?tab=settings#settings-federation"
    );
  });

  it("solo: no sharing hint when the primary space is shared", async () => {
    replies[`GET ${BASE}/settings`] = ok(settings("solo"));
    replies[`GET ${BASE}/links`] = ok([link({ peer_kind: "solo", state: "active" })]);
    replies[SHARING] = sharing(true);
    renderWithIntl(<AdminFederationPage />);
    await ready();
    await waitFor(() => expect(sent(SHARING)).toHaveLength(1));
    expect(screen.queryByRole("link", { name: HINT })).toBeNull();
  });

  it.each([
    ["solo", "revoked"],
    ["platform", "active"],
  ] as const)("%s with a %s link: does not read the sharing state", async (kind, state) => {
    replies[`GET ${BASE}/settings`] = ok(settings(kind));
    replies[`GET ${BASE}/links`] = ok([link({ state })]);
    renderWithIntl(<AdminFederationPage />);
    await ready();
    expect(sent(SHARING)).toHaveLength(0);
  });

  it("platform: never offers two way for a request of a solo instance", async () => {
    replies[`GET ${BASE}/links`] = ok([link({ peer_kind: "solo", requested_mode: "one_way" })]);
    renderWithIntl(<AdminFederationPage />);
    await ready();
    expect(screen.getByRole("button", { name: "Accept" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Accept two way" })).toBeNull();
  });

  it("offers both accept options for a two way request and sends the chosen mode", async () => {
    replies[`GET ${BASE}/links`] = ok([link()]);
    replies[`POST ${BASE}/links/l1/accept`] = ok(link({ state: "active" }));
    renderWithIntl(<AdminFederationPage />);
    await ready();
    expect(screen.getByRole("button", { name: "Accept two way" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Accept one way only" }));
    await waitFor(() => expect(sent(`POST ${BASE}/links/l1/accept`)[0]?.body).toEqual({ mode: "one_way" }));
  });

  it("offers one accept option for a one way request", async () => {
    replies[`GET ${BASE}/links`] = ok([link({ requested_mode: "one_way" })]);
    renderWithIntl(<AdminFederationPage />);
    await ready();
    expect(screen.getByRole("button", { name: "Accept" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Accept two way" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Accept one way only" })).toBeNull();
    expect(screen.getByText("If accepted: This instance can search the content of the other instance.")).toBeInTheDocument();
  });

  it("shows direction, downgrade and undelivered state", async () => {
    replies[`GET ${BASE}/links`] = ok([
      link({ id: "a", direction: "outbound", state: "active", mode: "one_way", share_out: true, effective: true, downgraded: true }),
      link({ id: "b", peer_fqdn: "other.example.com", direction: "outbound", requested_mode: "one_way", state: "pending_out" }),
    ]);
    renderWithIntl(<AdminFederationPage />);
    await ready();
    const active = within(screen.getByRole("region", { name: "Active links" }));
    expect(active.getByText("The other instance can search the content of this instance.")).toBeInTheDocument();
    expect(active.getByText("Downgraded to one way")).toBeInTheDocument();
    expect(within(screen.getByRole("region", { name: "Requests sent" })).getByText("Not delivered yet")).toBeInTheDocument();
  });

  it("runs the step-up flow and repeats the request with the token", async () => {
    replies[`PATCH ${BASE}/settings`] = (init) =>
      (init.headers as Record<string, string>)["X-Noct-Step-Up"] === "proof"
        ? ok({ ...settings("platform"), accept_solo_joins: true })
        : problem(403, "step_up_required");
    replies["POST /api/v1/admin/step-up"] = ok({ step_up_token: "proof", expires_in: 60 });
    renderWithIntl(
      <>
        <AdminFederationPage />
        <StepUpDialogHost />
      </>
    );
    await ready();
    fireEvent.click(screen.getByRole("switch"));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("Current password"), { target: { value: "synthetic" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(sent(`PATCH ${BASE}/settings`)).toHaveLength(2));
    expect(sent(`PATCH ${BASE}/settings`)[1].headers["X-Noct-Step-Up"]).toBe("proof");
    expect(sent(`PATCH ${BASE}/settings`)[1].body).toEqual({ accept_solo_joins: true });
  });

  it("deletes only after the domain is typed", async () => {
    replies[`GET ${BASE}/links`] = ok([link({ state: "revoked" })]);
    replies[`DELETE ${BASE}/links/l1`] = { status: 204 };
    renderWithIntl(<AdminFederationPage />);
    await ready();
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByText(/cannot be undone/)).toBeInTheDocument();
    expect(dialog.getByRole("button", { name: "Delete" })).toBeDisabled();
    expect(sent(`DELETE ${BASE}/links/l1`)).toHaveLength(0);
    fireEvent.change(dialog.getByRole("textbox"), { target: { value: "peer.example.com" } });
    fireEvent.click(dialog.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(sent(`DELETE ${BASE}/links/l1`)).toHaveLength(1));
  });

  it("asks before revoking an active link", async () => {
    replies[`GET ${BASE}/links`] = ok([link({ state: "active", effective: true, share_in: true })]);
    renderWithIntl(<AdminFederationPage />);
    await ready();
    fireEvent.click(screen.getByRole("button", { name: "Revoke" }));
    fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Keep it" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(calls.every((c) => c.key.startsWith("GET "))).toBe(true);
  });

  it.each([
    ["peer_unverified", "The instance could not be verified. Check the domain and its DNS record."],
    ["link_limit", "Link limit reached."],
    ["link_exists", "An open link with this instance already exists."],
    ["peer_refused", "The instance refused the request (link_cooldown)."],
    ["something_new", "Raw detail: link_cooldown."],
  ])("shows the message of error code %s", async (code, message) => {
    replies[`POST ${BASE}/links`] = problem(409, code, "Raw detail: link_cooldown.");
    renderWithIntl(<AdminFederationPage />);
    await ready();
    fireEvent.change(screen.getByLabelText("Instance domain (FQDN)"), { target: { value: "peer.example.com" } });
    fireEvent.click(screen.getByRole("button", { name: "Send request" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(message);
    // The typed domain stays for a retry.
    expect(screen.getByLabelText("Instance domain (FQDN)")).toHaveValue("peer.example.com");
  });

  it("renders remote strings as plain text", async () => {
    const message = '<img src=x onerror="alert(1)"> https://example.com/click';
    const name = "<b>peer</b>.example.com";
    replies[`GET ${BASE}/links`] = ok([link({ message, peer_fqdn: name })]);
    replies[`GET ${BASE}/notices`] = ok([
      { id: "n1", sender_fqdn: name, blocked_fqdn: "<script>x</script>", state: "proposed", created_at: "2026-01-01T00:00:00Z", decided_at: null },
    ]);
    const { container } = renderWithIntl(<AdminFederationPage />);
    await ready();
    expect(screen.getByText(message)).toBeInTheDocument();
    expect(screen.getByText(name)).toBeInTheDocument();
    expect(screen.getByText("Blocked instance: <script>x</script>")).toBeInTheDocument();
    expect(container.querySelector("img, script, b, a")).toBeNull();
  });

  it("confirms a notice, dismisses it and unblocks", async () => {
    replies[`GET ${BASE}/blocks`] = ok([{ fqdn: "bad.example.com", blocked_at: null }]);
    replies[`GET ${BASE}/notices`] = ok([
      { id: "n1", sender_fqdn: "peer.example.com", blocked_fqdn: "spam.example.com", state: "proposed", created_at: "2026-01-01T00:00:00Z", decided_at: null },
    ]);
    replies[`POST ${BASE}/notices/n1/confirm`] = ok({});
    replies[`POST ${BASE}/notices/n1/dismiss`] = ok({});
    replies[`DELETE ${BASE}/blocks/bad.example.com`] = { status: 204 };
    renderWithIntl(<AdminFederationPage />);
    await ready();
    for (const [button, key] of [
      ["Block it too", `POST ${BASE}/notices/n1/confirm`],
      ["Dismiss notice", `POST ${BASE}/notices/n1/dismiss`],
      ["Unblock", `DELETE ${BASE}/blocks/bad.example.com`],
    ]) {
      await waitFor(() => expect(screen.getByRole("button", { name: button })).toBeEnabled());
      fireEvent.click(screen.getByRole("button", { name: button }));
      await waitFor(() => expect(sent(key)).toHaveLength(1));
    }
  });
});
