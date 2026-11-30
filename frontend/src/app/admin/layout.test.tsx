import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import AdminLayout from "@/app/admin/layout";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({ mode: "solo" as "solo" | "platform" }));

vi.mock("next/navigation", () => ({ useRouter: () => ({ replace: vi.fn(), push: vi.fn() }), usePathname: () => "/admin" }));
vi.mock("@/components/shell/DashboardShell", () => ({
  DashboardShell: ({ items, children }: { items: { href: string; label: string }[]; children: React.ReactNode }) => (
    <div>
      <ul>{items.map((i) => <li key={i.href}><a href={i.href}>{i.label}</a></li>)}</ul>
      {children}
    </div>
  ),
}));
vi.mock("@/components/ThemeToggle", () => ({ ThemeToggle: () => null }));
vi.mock("@/components/admin/StepUpDialog", () => ({ StepUpDialogHost: () => <div data-testid="step-up-host" /> }));
vi.mock("@/lib/auth-context", () => {
  const authFetch = (fn: (token: string) => unknown) => Promise.resolve(fn("tok"));
  return {
    useAuth: () => ({ user: { platform_role: "super_admin", username: "foo" }, loading: false, logout: vi.fn(), authFetch }),
  };
});
vi.mock("@/lib/api", () => ({
  api: {
    config: { get: () => Promise.resolve({ deployment_mode: h.mode }) },
    admin: { getConfig: () => Promise.resolve({ infrastructure: { modules: [] } }) },
  },
}));

beforeEach(() => {
  h.mode = "solo";
});

describe("admin nav", () => {
  it("solo: shows Collaborators and hides Users", async () => {
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await waitFor(() => expect(screen.getByRole("link", { name: "Collaborators" })).toHaveAttribute("href", "/admin/utenti/nuovo"));
    expect(screen.queryByRole("link", { name: "Users" })).toBeNull();
  });

  it("platform: shows Users and hides Collaborators", async () => {
    h.mode = "platform";
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await waitFor(() => expect(screen.getByRole("link", { name: "Users" })).toBeInTheDocument());
    expect(screen.queryByRole("link", { name: "Collaborators" })).toBeNull();
  });

  it("solo: hides the site texts entry", async () => {
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await waitFor(() => expect(screen.getByRole("link", { name: "Collaborators" })).toBeInTheDocument());
    expect(screen.queryByRole("link", { name: "Site texts" })).toBeNull();
  });

  it("platform: shows the site texts entry", async () => {
    h.mode = "platform";
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await waitFor(() => expect(screen.getByRole("link", { name: "Site texts" })).toHaveAttribute("href", "/admin/testi"));
  });
});

describe("admin step-up", () => {
  it("mounts the confirmation dialog host", () => {
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    expect(screen.getByTestId("step-up-host")).toBeInTheDocument();
  });
});
