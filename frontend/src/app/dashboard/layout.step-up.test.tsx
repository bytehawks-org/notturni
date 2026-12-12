import { screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import DashboardLayout from "@/app/dashboard/layout";
import { renderWithIntl } from "@/test/render";

vi.mock("next/navigation", () => ({
  useRouter: () => ({ replace: vi.fn(), push: vi.fn() }),
  usePathname: () => "/dashboard/profile",
}));
vi.mock("@/components/admin/StepUpDialog", () => ({ StepUpDialogHost: () => <div data-testid="step-up-host" /> }));
vi.mock("@/components/shell/DashboardShell", () => ({ DashboardShell: () => null }));
vi.mock("@/components/shell/UiLanguagePicker", () => ({ UiLanguagePicker: () => null }));
vi.mock("@/components/ThemeToggle", () => ({ ThemeToggle: () => null }));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => null }));
vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteFlags: () => ({ isSolo: false }) }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({ user: { platform_role: "super_admin", username: "foo" }, loading: false, logout: vi.fn() }),
}));

describe("dashboard step-up", () => {
  it("mounts the dialog host once, for the MFA settings of the profile page", () => {
    renderWithIntl(<DashboardLayout>x</DashboardLayout>);
    expect(screen.getAllByTestId("step-up-host")).toHaveLength(1);
  });
});
