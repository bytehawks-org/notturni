import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import AdminDomainsPage from "@/app/admin/domini/page";
import { renderWithIntl } from "@/test/render";

const auth = vi.hoisted(() => ({ authFetch: (fn: (token: string) => unknown) => Promise.resolve().then(() => fn("tok")) }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => auth }));
const domain = vi.hoisted(() => ({ adminList: vi.fn(), adminRemove: vi.fn() }));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {
    constructor(public status: number, message: string) {
      super(message);
    }
  },
  api: { blogs: { domain } },
}));

const row = {
  id: "d1",
  domain: "diario.example.org",
  status: "verified",
  active: true,
  blog_slug: "diario",
  blog_title: "Diario",
  owner_username: "anna",
  verified_at: "2026-01-02T00:00:00Z",
  created_at: "2026-01-01T00:00:00Z",
};

beforeEach(() => {
  domain.adminList.mockReset().mockResolvedValue([row]);
  domain.adminRemove.mockReset().mockResolvedValue(undefined);
});

describe("admin Space domains", () => {
  it("lists the domains and removes one after the typed confirmation", async () => {
    renderWithIntl(<AdminDomainsPage />);
    expect(await screen.findByText("diario.example.org")).toBeTruthy();
    expect(screen.getByText("@anna")).toBeTruthy();
    expect(screen.getByText("active")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    fireEvent.change(screen.getByPlaceholderText("diario.example.org"), { target: { value: "diario.example.org" } });
    const buttons = screen.getAllByRole("button", { name: "Remove" });
    fireEvent.click(buttons[buttons.length - 1]);
    await waitFor(() => expect(domain.adminRemove).toHaveBeenCalledWith("tok", "d1"));
    expect(await screen.findByText("Domain removed.")).toBeTruthy();
  });

  it("filters by the search text", async () => {
    renderWithIntl(<AdminDomainsPage />);
    await screen.findByText("diario.example.org");
    fireEvent.change(screen.getByLabelText("Search by domain or Space"), { target: { value: "diario" } });
    await waitFor(() => expect(domain.adminList).toHaveBeenLastCalledWith("tok", "diario"));
  });
});
