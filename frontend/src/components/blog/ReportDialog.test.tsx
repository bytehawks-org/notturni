import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { ReportButton } from "@/components/blog/ReportDialog";
import { renderWithIntl } from "@/test/render";

const state = vi.hoisted(() => ({ solo: false, loggedIn: false }));
vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true,
  useSiteFlags: () => ({ isSolo: state.solo, subdomainsEnabled: false }),
}));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: state.loggedIn ? { username: "anna" } : null,
    loading: false,
    authFetch: vi.fn(),
  }),
}));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));

const target = { type: "post" as const, id: "00000000-0000-4000-8000-000000000001" };

describe("ReportButton visibility (mode x login)", () => {
  beforeEach(() => {
    state.solo = false;
    state.loggedIn = false;
  });

  it("platform, anonymous: link to login", () => {
    renderWithIntl(<ReportButton target={target} />);
    expect(screen.getByRole("link")).toHaveAttribute("href", "/login");
  });

  it("platform, logged in: report button", () => {
    state.loggedIn = true;
    renderWithIntl(<ReportButton target={target} />);
    expect(screen.getByRole("button")).toBeInTheDocument();
  });

  it("solo, anonymous: link to login", () => {
    state.solo = true;
    renderWithIntl(<ReportButton target={target} />);
    expect(screen.getByRole("link")).toHaveAttribute("href", "/login");
  });

  it("solo, logged in: renders nothing", () => {
    state.solo = true;
    state.loggedIn = true;
    const { container } = renderWithIntl(<ReportButton target={target} />);
    expect(container).toBeEmptyDOMElement();
  });
});
