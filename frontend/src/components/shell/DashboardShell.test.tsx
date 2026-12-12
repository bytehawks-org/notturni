import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { DashboardShell, type NavItem } from "@/components/shell/DashboardShell";
import { renderWithIntl } from "@/test/render";

vi.mock("next/navigation", () => ({ usePathname: () => "/dashboard" }));
vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteName: () => "Notturni" }));

const items: NavItem[] = [
  { href: "/a", label: "Alpha", mobile: true, section: "Uno" },
  { href: "/b", label: "Beta", mobile: true, section: "Uno" },
  { href: "/c", label: "Gamma", mobile: false, section: "Due" },
  { href: "/d", label: "Delta", mobile: true, section: "Due" },
  { href: "/e", label: "Epsilon", mobile: true, separated: true },
];

describe("DashboardShell sections", () => {
  it("renders each section heading once, before its first item", () => {
    renderWithIntl(<DashboardShell items={items}>x</DashboardShell>);
    const headings = Array.from(document.querySelectorAll("aside p")).map((p) => p.textContent);
    expect(headings).toEqual(["Uno", "Due"]);
  });

  it("omits headings for items without a section", () => {
    renderWithIntl(<DashboardShell items={[{ href: "/x", label: "X", mobile: true }]}>x</DashboardShell>);
    expect(document.querySelectorAll("aside p")).toHaveLength(0);
  });

  it("gives the 'More' button a 44px target and opens the full list", () => {
    renderWithIntl(<DashboardShell items={items}>x</DashboardShell>);
    const more = screen.getByRole("button", { name: "More" });
    expect(more).toHaveAttribute("aria-expanded", "false");
    expect(more.className).toContain("min-h-11");
    fireEvent.click(more);
    expect(more).toHaveAttribute("aria-expanded", "true");
    expect(screen.getAllByRole("link", { name: "Gamma" }).some((a) => a.getAttribute("href") === "/c")).toBe(true);
  });

  it("shows no More button when every item fits in the tab bar", () => {
    renderWithIntl(<DashboardShell items={[{ href: "/a", label: "Alpha", mobile: true }]}>x</DashboardShell>);
    expect(screen.queryByRole("button", { name: "More" })).toBeNull();
  });
});
