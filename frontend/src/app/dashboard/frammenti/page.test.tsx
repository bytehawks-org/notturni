import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import FragmentsPage from "@/app/dashboard/frammenti/page";
import { renderWithIntl } from "@/test/render";

const flags = vi.hoisted(() => ({ isSolo: false, subdomainsEnabled: true }));
vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteFlags: () => flags }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { id: "u1", username: "foo" },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));

const api = vi.hoisted(() => ({ fragments: { listMine: vi.fn(), remove: vi.fn() } }));
vi.mock("@/lib/api", () => {
  class ApiClientError extends Error {}
  return { ApiClientError, api };
});

/** Synthetic fragment saved on May 1st of the given year. */
const fragment = (i: number, year: number) => ({
  id: `f${i}`,
  text: `Quote ${i}`,
  created_at: `${year}-05-01T00:00:00Z`,
  post_title: `Post ${i}`,
  author_display_name: "Anna",
  permalink: `/foo/post-${i}`,
});

beforeEach(() => {
  flags.isSolo = false;
  api.fragments.listMine.mockReset();
});

describe("dashboard fragments: visibility", () => {
  it("has no visibility toggle, so no fragment is ever changed from this page", async () => {
    api.fragments.listMine.mockResolvedValue([fragment(1, 2025)]);
    renderWithIntl(<FragmentsPage />);
    await screen.findByText("“Quote 1”");

    expect(screen.queryByText("Private")).toBeNull();
    expect(screen.queryByText("Public")).toBeNull();
    expect(screen.queryByRole("button", { name: /visibility|visibilità/i })).toBeNull();
  });
});

describe("dashboard fragments: pagination and filters", () => {
  it("pages 20 fragments at a time", async () => {
    api.fragments.listMine.mockResolvedValue(Array.from({ length: 25 }, (_, i) => fragment(i, 2025)));
    renderWithIntl(<FragmentsPage />);

    expect(await screen.findByText("“Quote 0”")).toBeInTheDocument();
    expect(screen.queryByText("“Quote 20”")).toBeNull();
    expect(screen.getByText("Page 1 of 2")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: /Next/ }));
    expect(screen.getByText("“Quote 20”")).toBeInTheDocument();
  });

  it("searches the fragment text and the post title", async () => {
    api.fragments.listMine.mockResolvedValue([fragment(1, 2025), fragment(2, 2025)]);
    renderWithIntl(<FragmentsPage />);
    await screen.findByText("“Quote 1”");

    await userEvent.type(screen.getByRole("searchbox"), "post 2");
    expect(screen.queryByText("“Quote 1”")).toBeNull();
    expect(screen.getByText("“Quote 2”")).toBeInTheDocument();
  });

  it("filters by the year of the saving date", async () => {
    api.fragments.listMine.mockResolvedValue([fragment(1, 2024), fragment(2, 2025)]);
    renderWithIntl(<FragmentsPage />);
    await screen.findByText("“Quote 1”");

    await userEvent.selectOptions(screen.getByLabelText("Year"), "2024");
    expect(screen.getByText("“Quote 1”")).toBeInTheDocument();
    expect(screen.queryByText("“Quote 2”")).toBeNull();
  });
});
