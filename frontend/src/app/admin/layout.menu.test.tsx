import { waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import AdminLayout from "@/app/admin/layout";
import type { NavItem } from "@/components/shell/DashboardShell";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({
  mode: "solo" as "solo" | "platform",
  role: "super_admin",
  nav: [] as NavItem[],
  blogLink: undefined as { href: string; label: string; icon?: string } | undefined,
  modules: [] as string[],
  getConfig: vi.fn(),
  authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
}));

vi.mock("next/navigation", () => ({ useRouter: () => ({ replace: vi.fn(), push: vi.fn() }), usePathname: () => "/admin" }));
vi.mock("@/components/shell/DashboardShell", () => ({
  DashboardShell: ({ items, blogLink }: { items: NavItem[]; blogLink?: { href: string; label: string; icon?: string } }) => {
    h.nav = items;
    h.blogLink = blogLink;
    return null;
  },
}));
vi.mock("@/components/ThemeToggle", () => ({ ThemeToggle: () => null }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({ user: { platform_role: h.role, username: "foo" }, loading: false, logout: vi.fn(), authFetch: h.authFetch }),
}));
vi.mock("@/lib/api", () => ({
  api: { config: { get: () => Promise.resolve({ deployment_mode: h.mode }) }, admin: { getConfig: h.getConfig } },
}));

const hrefs = () => h.nav.map((i) => i.href);

// Waits until the deploy mode is resolved (the menu changes after the fetch).
async function settle(marker: string | null) {
  await waitFor(() => expect(marker === null ? hrefs() : hrefs()).toBeDefined());
  if (marker !== null) await waitFor(() => expect(hrefs()).toContain(marker));
}

beforeEach(() => {
  h.nav = [];
  h.role = "super_admin";
  h.mode = "solo";
  h.modules = [];
  h.getConfig.mockReset().mockImplementation(() => Promise.resolve({ infrastructure: { modules: h.modules } }));
});

describe("admin menu sections and visibility", () => {
  it("moderatore: only comment moderation under Moderazione", async () => {
    h.role = "moderatore";
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await settle(null);
    expect(h.nav.map((i) => [i.href, i.section])).toEqual([["/admin/moderazione-commenti", "Moderation"]]);
  });

  it("amministratore, platform: content, users, site and system items", async () => {
    h.role = "amministratore";
    h.mode = "platform";
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await settle("/admin/utenti");
    expect(hrefs()).toEqual([
      "/admin/pagine",
      "/admin/blog",
      "/admin/moderazione",
      "/admin/moderazione-commenti",
      "/admin/utenti",
      "/admin/seo",
      "/admin/testi",
      "/admin/legale",
      "/admin/impaginazione",
      "/admin/domini",
      "/admin/snippet",
      "/admin/newsletter",
      "/admin/registro",
      "/admin/gdpr",
    ]);
    expect(h.nav.find((i) => i.href === "/admin/testi")?.section).toBe("Site");
    expect(h.nav.find((i) => i.href === "/admin/registro")?.section).toBe("System");
  });

  it("super_admin, solo: collaborators, system items and no users or texts", async () => {
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await settle("/admin/setup");
    expect(hrefs()).not.toContain("/admin/utenti");
    expect(hrefs()).not.toContain("/admin/testi");
    expect(hrefs()).not.toContain("/admin/impaginazione");
    expect(hrefs()).toContain("/admin/utenti/nuovo");
    expect(hrefs()).toContain("/admin/git-sync");
    expect(hrefs()).toContain("/admin/impostazioni");
    expect(h.nav.find((i) => i.href === "/admin/utenti/nuovo")?.section).toBe("Users");
  });

  it("super_admin, platform: no setup wizard", async () => {
    h.mode = "platform";
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await settle("/admin/utenti");
    expect(hrefs()).not.toContain("/admin/setup");
    expect(hrefs()).not.toContain("/admin/utenti/nuovo");
  });
});

describe("personal dashboard link", () => {
  it("is passed to the shell as the top sidebar link", async () => {
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await settle("/admin/setup");
    expect(h.blogLink).toEqual({ href: "/dashboard", label: "← Back to my dashboard", icon: "✎" });
  });
});

describe("federation menu entry", () => {
  it.each(["solo", "platform"] as const)("super_admin with the module enabled, %s", async (mode) => {
    h.mode = mode;
    h.modules = ["federation"];
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await settle("/admin/federazione");
    expect(h.nav.find((i) => i.href === "/admin/federazione")).toMatchObject({ label: "Federation", section: "System" });
  });

  it("is hidden when the module is disabled", async () => {
    h.modules = ["pages"];
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await settle("/admin/setup");
    expect(h.getConfig).toHaveBeenCalled();
    expect(hrefs()).not.toContain("/admin/federazione");
  });

  it.each(["amministratore", "moderatore"])("is hidden for %s, without reading the configuration", async (role) => {
    h.role = role;
    h.modules = ["federation"];
    renderWithIntl(<AdminLayout>x</AdminLayout>);
    await settle("/admin/moderazione-commenti");
    expect(h.getConfig).not.toHaveBeenCalled();
    expect(hrefs()).not.toContain("/admin/federazione");
  });
});
