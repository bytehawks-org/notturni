import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { StepUpDialogHost } from "@/components/admin/StepUpDialog";
import { resetStepUp } from "@/lib/step-up";
import type { AdminDirectory, DirectoryEntry, FederationLink } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

import { DirectoryCard } from "./DirectoryCard";

const h = vi.hoisted(() => ({
  authFetch: (fn: (token: string) => Promise<unknown>) => fn("tok"),
}));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => ({ authFetch: h.authFetch }) }));
vi.mock("@/lib/site", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/site")>()),
  siteHost: () => "self.example.com",
}));

const BASE = "/api/v1/admin/federation/directory";
const TAKEOVER = `${BASE}/takeover`;

const directory = (changes: Partial<AdminDirectory> = {}): AdminDirectory => ({
  config: {
    url: "https://directory.example.com",
    url_error: null,
    register: false,
    description: "",
    languages: [],
    authority_key: null,
    is_authority: false,
  },
  registration: { status: "disabled", authority: null, registered_at: null, last_attempt_at: null, last_error: null },
  pending_removals: [],
  replica: null,
  sync: null,
  entries_source: null,
  entries: [],
  ...changes,
});

const replica = (changes: Partial<NonNullable<AdminDirectory["replica"]>> = {}) => ({
  authority: "directory.example.com",
  seq: 7,
  generated_at: "2026-11-29T10:00:00Z",
  expires_at: "2026-12-06T10:00:00Z",
  fetched_at: "2026-11-29T12:00:00Z",
  age_seconds: 7200,
  stale: false,
  entries: 2,
  ...changes,
});

const entry = (fqdn: string, changes: Partial<DirectoryEntry> = {}): DirectoryEntry => ({
  fqdn,
  kind: "platform",
  name: `Name of ${fqdn}`,
  description: "",
  languages: [],
  protocol_versions: ["1"],
  keys: [],
  dnssec: null,
  software_version: "0.2.2",
  status: "active",
  last_verified_at: null,
  ...changes,
});

const link = (peer_fqdn: string, state: FederationLink["state"]): FederationLink =>
  ({ id: peer_fqdn, peer_fqdn, state } as unknown as FederationLink);

type Reply = { status: number; body?: unknown };
type Handler = Reply | ((init: RequestInit) => Reply);
let replies: Record<string, Handler>;
let calls: { key: string; headers: Record<string, string> }[];

const ok = (body: unknown, status = 200): Reply => ({ status, body });
const problem = (status: number, code: string, detail = "detail"): Reply => ({ status, body: { code, detail } });
const sent = (k: string) => calls.filter((c) => c.key === k);

beforeEach(() => {
  calls = [];
  replies = { [`GET ${BASE}`]: ok(directory()) };
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    const k = `${init.method ?? "GET"} ${url.slice(url.indexOf("/api/"))}`;
    calls.push({ key: k, headers: (init.headers ?? {}) as Record<string, string> });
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

function renderCard(links: FederationLink[] = [], onRequestLink = vi.fn()) {
  renderWithIntl(
    <>
      <DirectoryCard links={links} onRequestLink={onRequestLink} />
      <StepUpDialogHost />
    </>
  );
  return { onRequestLink };
}

async function confirmStepUp() {
  replies["POST /api/v1/admin/step-up"] = ok({ step_up_token: "proof", expires_in: 60 });
  const dialog = await screen.findByRole("dialog");
  fireEvent.change(within(dialog).getByLabelText("Current password"), { target: { value: "synthetic" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Confirm" }));
}

describe("DirectoryCard: section states", () => {
  it("shows the disabled state when the URL is empty and registration is off", async () => {
    replies[`GET ${BASE}`] = ok(directory({ config: { ...directory().config, url: "" } }));
    renderCard();
    expect(await screen.findByText("Directory URL: disabled (no URL set)")).toBeInTheDocument();
    expect(screen.getByText("No copy: the directory URL is empty.")).toBeInTheDocument();
    expect(screen.getByText("Not listed. Registration is off.")).toBeInTheDocument();
  });

  it("shows the registered state with the authority", async () => {
    replies[`GET ${BASE}`] = ok(
      directory({
        config: { ...directory().config, register: true },
        registration: {
          status: "registered",
          authority: "directory.example.com",
          registered_at: "2026-11-01T10:00:00Z",
          last_attempt_at: null,
          last_error: null,
        },
      })
    );
    renderCard();
    expect(await screen.findByText(/Listed at directory\.example\.com since/)).toBeInTheDocument();
    expect(screen.getByText("Registration: on (NOCT_DIRECTORY_REGISTER)")).toBeInTheDocument();
  });

  it("shows the failed state with the last error in words", async () => {
    replies[`GET ${BASE}`] = ok(
      directory({
        config: { ...directory().config, register: true },
        registration: {
          status: "failed",
          authority: "directory.example.com",
          registered_at: null,
          last_attempt_at: "2026-11-30T08:00:00Z",
          last_error: "throttled",
        },
      })
    );
    renderCard();
    expect(
      await screen.findByText("The last registration attempt failed: too many requests, retried later. It is retried automatically.")
    ).toBeInTheDocument();
  });

  it("shows pending removals with their error", async () => {
    replies[`GET ${BASE}`] = ok(
      directory({ pending_removals: [{ authority: "old.example.com", last_attempt_at: null, last_error: "http_503" }] })
    );
    renderCard();
    expect(await screen.findByText("Pending removals")).toBeInTheDocument();
    expect(screen.getByText("old.example.com: HTTP 503")).toBeInTheDocument();
  });

  it("shows the copy age and no stale warning for a fresh copy", async () => {
    replies[`GET ${BASE}`] = ok(directory({ replica: replica(), entries_source: "replica" }));
    renderCard();
    expect(await screen.findByText("Generated 2 h ago.")).toBeInTheDocument();
    expect(screen.queryByText(/This copy has expired/)).toBeNull();
  });

  it("warns when the copy is stale", async () => {
    replies[`GET ${BASE}`] = ok(directory({ replica: replica({ stale: true, age_seconds: 3 * 86400 }) }));
    renderCard();
    expect(await screen.findByText("This copy has expired. Its entries may be out of date.")).toBeInTheDocument();
    expect(screen.getByText("Generated 3 d ago.")).toBeInTheDocument();
  });

  it("says that a takeover is manual and shows the steps when the module is off", async () => {
    replies[`GET ${BASE}`] = ok(directory({ replica: replica() }));
    renderCard();
    expect(await screen.findByText(/To become the directory authority, do these steps in order/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Take over as authority" })).toBeNull();
  });

  it("offers no takeover without a copy from another authority", async () => {
    replies[`GET ${BASE}`] = ok(directory({ config: { ...directory().config, is_authority: true } }));
    renderCard();
    expect(await screen.findByText(/No copy from another authority is stored yet/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Take over as authority" })).toBeNull();
  });

  it("shows a load error in words", async () => {
    replies[`GET ${BASE}`] = problem(500, "", "boom");
    renderCard();
    expect(await screen.findByText("boom")).toBeInTheDocument();
  });
});

describe("DirectoryCard: entries", () => {
  it("renders remote text as plain text and links the host only with safe rel", async () => {
    replies[`GET ${BASE}`] = ok(
      directory({ replica: replica(), entries: [entry("peer.example.com", { name: "<b>bold</b>" })] })
    );
    renderCard();
    expect(await screen.findByText("<b>bold</b>")).toBeInTheDocument();
    expect(document.querySelector("b")).toBeNull();
    const open = screen.getByRole("link", { name: "Open site" });
    expect(open).toHaveAttribute("href", "https://peer.example.com");
    expect(open).toHaveAttribute("rel", "noopener noreferrer nofollow");
  });

  it("gives no request button for this instance or a linked one, and pre-fills the form on request", async () => {
    replies[`GET ${BASE}`] = ok(
      directory({
        replica: replica(),
        entries: [
          entry("self.example.com"),
          entry("linked.example.com"),
          entry("closed.example.com"),
          entry("free.example.com"),
        ],
      })
    );
    const { onRequestLink } = renderCard([link("linked.example.com", "active"), link("closed.example.com", "rejected")]);
    expect(await screen.findByText("This instance")).toBeInTheDocument();
    expect(screen.getByText("Already linked")).toBeInTheDocument();
    const buttons = screen.getAllByRole("button", { name: "Request link" });
    expect(buttons).toHaveLength(2);
    fireEvent.click(buttons[1]);
    expect(onRequestLink).toHaveBeenCalledWith("free.example.com");
    expect(sent(`POST ${TAKEOVER}`)).toEqual([]);
  });

  it("shows 50 entries at a time and filters on search and status client side", async () => {
    const many = Array.from({ length: 60 }, (_, i) => entry(`site${i}.example.com`));
    many[0] = entry("beta.example.com", { status: "unreachable" });
    replies[`GET ${BASE}`] = ok(directory({ replica: replica(), entries: many }));
    renderCard();
    expect(await screen.findByText("Showing 50 of 60")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Show more" }));
    expect(screen.getByText("Showing 60 of 60")).toBeInTheDocument();
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "beta" } });
    expect(screen.getByText("Showing 1 of 1")).toBeInTheDocument();
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "" } });
    fireEvent.click(screen.getByRole("radio", { name: "Unreachable" }));
    expect(screen.getByText("Showing 1 of 1")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Show more" })).toBeNull();
  });
});

describe("DirectoryCard: takeover", () => {
  const authority = { config: { ...directory().config, is_authority: true }, replica: replica() };

  it("confirms with the old authority name, then step-up, then shows the result and the instruction", async () => {
    let current = directory(authority);
    replies[`GET ${BASE}`] = () => ok(current);
    replies[`POST ${TAKEOVER}`] = (init) => {
      if ((init.headers as Record<string, string>)["X-Noct-Step-Up"] !== "proof") return problem(403, "step_up_required");
      current = directory({ ...authority, entries_source: "authority" });
      return ok({
        seq: 8,
        previous_authority: "directory.example.com",
        previous_seq: 7,
        imported: 2,
        skipped_blocked: 1,
        skipped_domain_limit: 0,
        replica_age_seconds: 7200,
        replica_expired: false,
      });
    };
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Take over as authority" }));
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText(/This is manual|other nodes|NOCT_DIRECTORY_URL/)).toBeInTheDocument();
    const confirm = within(dialog).getByRole("button", { name: "Take over" });
    expect(confirm).toBeDisabled();
    fireEvent.change(within(dialog).getByPlaceholderText("directory.example.com"), {
      target: { value: "directory.example.com" },
    });
    fireEvent.click(confirm);
    await confirmStepUp();
    expect(
      await screen.findByText(
        "Done: snapshot 8 is signed by this instance. The previous authority was directory.example.com (sequence 7)."
      )
    ).toBeInTheDocument();
    expect(screen.getByText("Imported 2 entries. Skipped 1 blocked and 0 over the domain limit.")).toBeInTheDocument();
    expect(screen.getByText(/set NOCT_DIRECTORY_URL to this instance/)).toBeInTheDocument();
    expect(sent(`POST ${TAKEOVER}`)).toHaveLength(2);
    expect(sent(`POST ${TAKEOVER}`)[1].headers["X-Noct-Step-Up"]).toBe("proof");
  });

  it("warns in the confirmation when the copy is stale", async () => {
    replies[`GET ${BASE}`] = ok(directory({ ...authority, replica: replica({ stale: true, age_seconds: 86400 * 2 }) }));
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Take over as authority" }));
    expect(screen.getByText(/The copy has expired \(2 d old\)/)).toBeInTheDocument();
  });

  it("sends nothing when the confirmation is cancelled", async () => {
    replies[`GET ${BASE}`] = ok(directory(authority));
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Take over as authority" }));
    fireEvent.click(screen.getByRole("button", { name: "Keep it" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(sent(`POST ${TAKEOVER}`)).toEqual([]);
  });

  it.each([
    ["directory_no_replica", "No verified copy of the directory is stored. Keep a copy first."],
    ["directory_replica_invalid", "The stored copy of the directory is not valid. Wait for a new copy."],
    ["already_taken_over", "This instance already is the directory authority."],
  ])("translates the %s error without taking over", async (code, text) => {
    replies[`GET ${BASE}`] = ok(directory(authority));
    replies[`POST ${TAKEOVER}`] = (init) =>
      (init.headers as Record<string, string>)["X-Noct-Step-Up"] === "proof" ? problem(409, code) : problem(403, "step_up_required");
    renderCard();
    fireEvent.click(await screen.findByRole("button", { name: "Take over as authority" }));
    fireEvent.change(screen.getByPlaceholderText("directory.example.com"), { target: { value: "directory.example.com" } });
    fireEvent.click(screen.getByRole("button", { name: "Take over" }));
    await confirmStepUp();
    expect(await screen.findByText(text)).toBeInTheDocument();
    expect(screen.queryByRole("status")).toBeNull();
  });
});
