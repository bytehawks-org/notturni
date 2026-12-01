import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import MyLinksPage from "@/app/dashboard/link/page";
import { renderWithIntl } from "@/test/render";

const api = vi.hoisted(() => ({ users: { myBibliography: vi.fn(), myLinks: vi.fn() } }));
vi.mock("@/lib/api", () => {
  class ApiClientError extends Error {}
  return { ApiClientError, api };
});
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { id: "u1", username: "foo" },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));

// Synthetic links on example.com, cited on May 1st of the given year.
const link = (i: number, year: number) => ({
  url: `https://example.com/page-${i}`,
  link_text: `Page ${i} title`,
  citations: [
    {
      post_title: `Post ${i}`,
      post_slug: `post-${i}`,
      permalink: `/foo/post-${i}`,
      locale: "en",
      used_at: `${year}-05-01T00:00:00Z`,
      blog_slug: "foo",
      blog_title: "Foo",
    },
  ],
});

beforeEach(() => {
  api.users.myLinks.mockReset();
});

describe("dashboard links: pagination and filters", () => {
  it("pages 20 links at a time", async () => {
    api.users.myLinks.mockResolvedValue(Array.from({ length: 25 }, (_, i) => link(i, 2025)));
    renderWithIntl(<MyLinksPage />);

    expect(await screen.findByText("Page 0 title")).toBeInTheDocument();
    expect(screen.queryByText("Page 20 title")).toBeNull();
    expect(screen.getByText("Page 1 of 2")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: /Next/ }));
    expect(screen.getByText("Page 20 title")).toBeInTheDocument();
    expect(screen.queryByText("Page 0 title")).toBeNull();
  });

  it("searches the URL and the citing post", async () => {
    api.users.myLinks.mockResolvedValue([link(1, 2025), link(2, 2025)]);
    renderWithIntl(<MyLinksPage />);
    await screen.findByText("Page 1 title");

    await userEvent.type(screen.getByRole("searchbox"), "post 2");
    expect(screen.queryByText("Page 1 title")).toBeNull();
    expect(screen.getByText("Page 2 title")).toBeInTheDocument();
  });

  it("filters by the year of the citation date", async () => {
    api.users.myLinks.mockResolvedValue([link(1, 2024), link(2, 2025)]);
    renderWithIntl(<MyLinksPage />);
    await screen.findByText("Page 1 title");

    await userEvent.selectOptions(screen.getByLabelText("Year"), "2025");
    expect(screen.queryByText("Page 1 title")).toBeNull();
    expect(screen.getByText("Page 2 title")).toBeInTheDocument();
  });
});
