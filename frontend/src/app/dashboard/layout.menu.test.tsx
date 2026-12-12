import { beforeEach, describe, expect, it, vi } from "vitest";

import DashboardLayout from "@/app/dashboard/layout";
import type { NavItem } from "@/components/shell/DashboardShell";
import { renderWithIntl } from "@/test/render";

const state = vi.hoisted(() => ({ solo: false, role: "user", nav: [] as NavItem[] }));
vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true,
  useSiteFlags: () => ({ isSolo: state.solo, subdomainsEnabled: false }),
}));
vi.mock("next/navigation", () => ({
  usePathname: () => "/dashboard",
  useRouter: () => ({ replace: vi.fn(), push: vi.fn() }),
}));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({ user: { username: "anna", platform_role: state.role }, loading: false, logout: vi.fn() }),
}));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => null }));
vi.mock("@/components/ThemeToggle", () => ({ ThemeToggle: () => null }));
vi.mock("@/components/shell/UiLanguagePicker", () => ({ UiLanguagePicker: () => null }));
vi.mock("@/components/shell/DashboardShell", () => ({
  DashboardShell: ({ items }: { items: NavItem[] }) => {
    state.nav = items;
    return null;
  },
}));

const hrefs = () => state.nav.map((i) => i.href);
const sectionOf = (href: string) => state.nav.find((i) => i.href === href)?.section;

describe("dashboard menu sections", () => {
  beforeEach(() => {
    state.nav = [];
    state.role = "user";
    state.solo = false;
  });

  it.each([
    ["user", false],
    ["moderatore", true],
    ["amministratore", true],
    ["super_admin", true],
  ])("role %s, platform: admin footer link visible=%s", (role, visible) => {
    state.role = role;
    state.solo = false;
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    if (visible) {
      expect(hrefs()).toContain("/admin");
      expect(state.nav.find((i) => i.href === "/admin")?.separated).toBe(true);
    } else {
      expect(hrefs()).not.toContain("/admin");
    }
  });

  it("platform: fragments are in Archivio", () => {
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    expect(sectionOf("/dashboard/frammenti")).toBe("Archive");
  });

  it("solo: no fragments item, Archivio still has its other items", () => {
    state.solo = true;
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    expect(hrefs()).not.toContain("/dashboard/frammenti");
    expect(sectionOf("/dashboard/bibliografia")).toBe("Archive");
    expect(sectionOf("/dashboard/mappa")).toBe("Archive");
  });

  it("groups: Contenuti, Archivio, Account", () => {
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    expect(sectionOf("/dashboard")).toBe("Content");
    expect(sectionOf("/dashboard/post")).toBe("Content");
    expect(sectionOf("/dashboard/pubblicazioni")).toBe("Content");
    expect(sectionOf("/dashboard/media")).toBe("Content");
    expect(sectionOf("/dashboard/link")).toBe("Archive");
    expect(sectionOf("/dashboard/profile")).toBe("Account");
    expect(sectionOf("/dashboard/token")).toBe("Account");
  });

  it("keeps every route visible for a plain user in platform mode", () => {
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    expect(hrefs()).toEqual([
      "/dashboard",
      "/dashboard/post",
      "/dashboard/pubblicazioni",
      "/dashboard/media",
      "/dashboard/bibliografia",
      "/dashboard/link",
      "/dashboard/mappa",
      "/dashboard/frammenti",
      "/dashboard/profile",
      "/dashboard/token",
    ]);
  });
});
