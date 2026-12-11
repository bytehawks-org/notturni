import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { SpaceDomainCard } from "@/components/dashboard/blog/SpaceDomainCard";
import type { Blog, BlogDomain } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const auth = vi.hoisted(() => ({ authFetch: (fn: (token: string) => unknown) => Promise.resolve().then(() => fn("tok")) }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => auth }));
const domain = vi.hoisted(() => ({ get: vi.fn() }));
vi.mock("@/lib/api", () => ({ ApiClientError: class extends Error {}, api: { blogs: { domain } } }));

const blog = { slug: "diario", custom_domain: null } as unknown as Blog;
const base: BlogDomain = {
  domain: "diario.example.org",
  status: "pending",
  txt_record_name: "_notturni-challenge.diario.example.org",
  txt_record_value: "notturni-verify=x",
  cname_target: "diario.example.com",
  active: false,
  verified_at: null,
  apex: false,
  a_records: [],
  aaaa_records: [],
};

beforeEach(() => domain.get.mockReset());

describe("SpaceDomainCard DNS records", () => {
  it("asks for a CNAME on a subdomain", async () => {
    domain.get.mockResolvedValue(base);
    renderWithIntl(<SpaceDomainCard blog={blog} isOwner />);
    expect(await screen.findByText("CNAME")).toBeTruthy();
    expect(screen.queryByText("A")).toBeNull();
  });

  it("asks for A/AAAA records on an apex domain", async () => {
    domain.get.mockResolvedValue({
      ...base,
      domain: "example.org",
      apex: true,
      a_records: ["192.168.10.1"],
      aaaa_records: ["2001:db8::1"],
    });
    renderWithIntl(<SpaceDomainCard blog={blog} isOwner />);
    expect(await screen.findByText("192.168.10.1")).toBeTruthy();
    expect(screen.getByText("AAAA")).toBeTruthy();
    expect(screen.queryByText("CNAME")).toBeNull();
  });

  it("explains the alternatives when the instance publishes no addresses", async () => {
    domain.get.mockResolvedValue({ ...base, domain: "example.org", apex: true });
    renderWithIntl(<SpaceDomainCard blog={blog} isOwner />);
    expect(await screen.findByText(/ALIAS\/ANAME record to diario.example.com/)).toBeTruthy();
  });
});
