import { beforeEach, describe, expect, it, vi } from "vitest";

import DashboardLayout from "@/app/dashboard/layout";
import type { NavItem } from "@/components/shell/DashboardShell";
import { renderWithIntl } from "@/test/render";

const state = vi.hoisted(() => ({
  solo: false,
  nav: [] as NavItem[],
  reader: false,
  path: "/dashboard",
  replace: vi.fn(),
  off: [] as string[],
}));
vi.mock("@/components/SiteConfigProvider", () => ({
  useModule: (name: string) => !state.off.includes(name),
  useModules: () => (name: string) => !state.off.includes(name),
  useSiteFlags: () => ({ isSolo: state.solo, subdomainsEnabled: false }),
}));
vi.mock("next/navigation", () => ({
  usePathname: () => state.path,
  useRouter: () => ({ replace: state.replace, push: vi.fn() }),
}));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({ user: { username: "anna", platform_role: "user", is_reader: state.reader }, loading: false, logout: vi.fn() }),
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

const FRAGMENTS_HREF = "/dashboard/frammenti";

describe("dashboard nav", () => {
  beforeEach(() => {
    state.nav = [];
    state.reader = false;
    state.path = "/dashboard";
    state.replace.mockClear();
    state.off = [];
  });

  it("hides the entries of the optional modules that are off", () => {
    state.solo = false;
    state.off = ["graph", "fragments", "notes", "publications"];
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    const hrefs = state.nav.map((i) => i.href);
    for (const href of ["/dashboard/mappa", FRAGMENTS_HREF, "/dashboard/bibliografia", "/dashboard/pubblicazioni"]) {
      expect(hrefs).not.toContain(href);
    }
    expect(hrefs).toContain("/dashboard/post");
    expect(hrefs).toContain("/dashboard/link");
  });

  it("solo: no fragments item", () => {
    state.solo = true;
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    expect(state.nav.map((i) => i.href)).not.toContain(FRAGMENTS_HREF);
    expect(state.nav.map((i) => i.href)).toContain("/dashboard/bibliografia");
  });

  it("platform: fragments item kept", () => {
    state.solo = false;
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    expect(state.nav.map((i) => i.href)).toContain(FRAGMENTS_HREF);
  });

  it("reader: only the profile item", () => {
    state.reader = true;
    state.path = "/dashboard/profile";
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    expect(state.nav.map((i) => i.href)).toEqual(["/dashboard/profile"]);
    expect(state.replace).not.toHaveBeenCalled();
  });

  it("reader: other dashboard pages redirect to the profile", () => {
    state.reader = true;
    state.path = "/dashboard/post";
    renderWithIntl(<DashboardLayout>{null}</DashboardLayout>);
    expect(state.replace).toHaveBeenCalledWith("/dashboard/profile");
    expect(state.nav).toEqual([]);
  });
});
