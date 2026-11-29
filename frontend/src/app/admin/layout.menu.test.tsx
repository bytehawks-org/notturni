import { waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import AdminLayout from "@/app/admin/layout";
import type { NavItem } from "@/components/shell/DashboardShell";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({ mode: "solo" as "solo" | "platform", role: "super_admin", nav: [] as NavItem[] }));

vi.mock("next/navigation", () => ({ useRouter: () => ({ replace: vi.fn(), push: vi.fn() }), usePathname: () => "/admin" }));
vi.mock("@/components/shell/DashboardShell", () => ({
  DashboardShell: ({ items }: { items: NavItem[] }) => {
    h.nav = items;
    return null;
  },
}));
vi.mock("@/components/ThemeToggle", () => ({ ThemeToggle: () => null }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({ user: { platform_role: h.role, username: "foo" }, loading: false, logout: vi.fn() }),
}));
vi.mock("@/lib/api", () => ({ api: { config: { get: () => Promise.resolve({ deployment_mode: h.mode }) } } }));

const hrefs = () => h.nav.map((i) => i.href);

// Attende che la modalità di deploy sia risolta (il menu cambia dopo la fetch).
async function settle(marker: string | null) {
  await waitFor(() => expect(marker === null ? hrefs() : hrefs()).toBeDefined());
  if (marker !== null) await waitFor(() => expect(hrefs()).toContain(marker));
}

beforeEach(() => {
  h.nav = [];
  h.role = "super_admin";
  h.mode = "solo";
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
