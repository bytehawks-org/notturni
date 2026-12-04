import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import AdminFederationPage from "@/app/admin/federazione/page";
import { StepUpDialogHost } from "@/components/admin/StepUpDialog";
import { resetStepUp } from "@/lib/step-up";
import type { FederationSettings } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({
  authFetch: (fn: (token: string) => Promise<unknown>) => fn("tok"),
  notify: () => {},
}));
vi.mock("@/lib/auth-context", () => {
  const user = { platform_role: "super_admin" };
  return { useAuth: () => ({ user, authFetch: h.authFetch }) };
});
vi.mock("@/components/ui/Toast", () => ({ useToast: () => h.notify }));
vi.mock("@/lib/site", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/site")>()),
  siteHost: () => "self.example.com",
}));

const BASE = "/api/v1/admin/federation";
const settings = (kind: "solo" | "platform"): FederationSettings => ({
  kind,
  accept_solo_joins: false,
  limits: { max_links: 10, max_platform_links: 6, max_solo_links: 5, max_joins: 3 },
});

const directory = {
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
  entries: [
    {
      fqdn: "free.example.com",
      kind: "platform",
      name: "Free",
      description: "",
      languages: [],
      protocol_versions: ["1"],
      keys: [],
      dnssec: null,
      software_version: "0.2.2",
      status: "active",
      last_verified_at: null,
    },
  ],
};

let replies: Record<string, { status: number; body: unknown }>;
let requested: string[];

beforeEach(() => {
  requested = [];
  replies = {
    [`GET ${BASE}/keys`]: { status: 200, body: [] },
    [`GET ${BASE}/links`]: { status: 200, body: [] },
    [`GET ${BASE}/blocks`]: { status: 200, body: [] },
    [`GET ${BASE}/notices`]: { status: 200, body: [] },
    [`GET ${BASE}/directory`]: { status: 200, body: directory },
  };
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    const k = `${init.method ?? "GET"} ${url.slice(url.indexOf("/api/"))}`;
    requested.push(k);
    const found = replies[k];
    if (!found) return new Response(JSON.stringify({ code: "not_found", detail: "x" }), { status: 404 });
    return new Response(JSON.stringify(found.body), { status: found.status, headers: { "content-type": "application/json" } });
  });
});

afterEach(() => {
  resetStepUp();
  vi.unstubAllGlobals();
});

describe("federation page: directory section", () => {
  it("is hidden in solo mode and never requests the directory", async () => {
    replies[`GET ${BASE}/settings`] = { status: 200, body: settings("solo") };
    renderWithIntl(
      <>
        <AdminFederationPage />
        <StepUpDialogHost />
      </>
    );
    // Wait until the page has loaded its data, so the absence below means something.
    await waitFor(() => expect(requested.some((k) => k.includes("/notices"))).toBe(true));
    await screen.findByText("Platform (one way)");
    expect(screen.queryByRole("region", { name: "Directory" })).toBeNull();
    expect(screen.queryByText("Copy of the directory")).toBeNull();
    expect(requested.some((k) => k.includes("/federation/directory"))).toBe(false);
  });

  it("on platform, a request link pre-fills the link form and sends nothing", async () => {
    replies[`GET ${BASE}/settings`] = { status: 200, body: settings("platform") };
    renderWithIntl(
      <>
        <AdminFederationPage />
        <StepUpDialogHost />
      </>
    );
    fireEvent.click(await screen.findByRole("button", { name: "Request link" }));
    await waitFor(() => expect((document.getElementById("fed-fqdn") as HTMLInputElement).value).toBe("free.example.com"));
    const form = document.getElementById("fed-fqdn")?.closest("form") as HTMLElement;
    expect(within(form).getByRole("button", { name: "Send request" })).toBeInTheDocument();
    expect(requested.some((k) => k.startsWith("POST"))).toBe(false);
  });
});
