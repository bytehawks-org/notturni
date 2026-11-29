import { beforeEach, describe, expect, it, vi } from "vitest";

import DashboardLayout from "@/app/dashboard/layout";
import type { NavItem } from "@/components/shell/DashboardShell";
import { renderWithIntl } from "@/test/render";

const state = vi.hoisted(() => ({ solo: false, nav: [] as NavItem[] }));
vi.mock("@/components/SiteConfigProvider", () => ({
  useSiteFlags: () => ({ isSolo: state.solo, subdomainsEnabled: false }),
}));
vi.mock("next/navigation", () => ({
  usePathname: () => "/dashboard",
  useRouter: () => ({ replace: vi.fn(), push: vi.fn() }),
}));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({ user: { username: "anna", platform_role: "user" }, loading: false, logout: vi.fn() }),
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
});
