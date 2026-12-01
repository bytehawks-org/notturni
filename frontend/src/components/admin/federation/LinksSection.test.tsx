import { screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { FederationLink } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

import { LinksSection, type LinkActions } from "./LinksSection";

const actions: LinkActions = { accept: vi.fn(), reject: vi.fn(), revoke: vi.fn(), remove: vi.fn() };

const link = (changes: Partial<FederationLink> = {}): FederationLink => ({
  id: "l1",
  peer_fqdn: "peer.example.com",
  direction: "outbound",
  requested_mode: "one_way",
  mode: "one_way",
  peer_kind: "platform",
  state: "active",
  share_out: true,
  share_in: false,
  effective: true,
  downgraded: false,
  delivered: true,
  message: null,
  created_at: "2026-01-01T10:00:00Z",
  expires_at: "2026-01-31T10:00:00Z",
  decided_at: "2026-01-02T10:00:00Z",
  dnssec: null,
  ...changes,
});

const DNSSEC_LABEL = "DNSSEC: reported by the resolver";

describe("LinksSection: DNSSEC badge", () => {
  it("shows the badge only when the resolver reported DNSSEC", () => {
    renderWithIntl(<LinksSection kind="platform" links={[link({ dnssec: true })]} busy={false} actions={actions} />);
    expect(screen.getByText(DNSSEC_LABEL)).toBeInTheDocument();
  });

  it.each([false, null])("shows no badge and no judgement for dnssec=%s", (dnssec) => {
    renderWithIntl(<LinksSection kind="platform" links={[link({ dnssec })]} busy={false} actions={actions} />);
    expect(screen.queryByText(/DNSSEC/)).toBeNull();
  });
});
