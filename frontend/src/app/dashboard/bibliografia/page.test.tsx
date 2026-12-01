import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import MyBibliographyPage from "@/app/dashboard/bibliografia/page";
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

/** Synthetic note cited once, on May 1st of the given year. */
const note = (i: number, year: number) => ({
  content: `Note ${i}`,
  author: null,
  title: null,
  source: null,
  issued: null,
  isbn: null,
  doi: null,
  url: null,
  page: null,
  kind: null,
  citations: [
    {
      post_title: `Post ${i}`,
      post_slug: `post-${i}`,
      permalink: `/foo/post-${i}`,
      locale: "en",
      idx: 1,
      used_at: `${year}-05-01T00:00:00Z`,
      blog_slug: "foo",
      blog_title: "Foo",
    },
  ],
});

beforeEach(() => {
  api.users.myBibliography.mockReset();
});

describe("dashboard bibliography: pagination and filters", () => {
  it("pages 20 notes at a time and keeps the numbering across pages", async () => {
    api.users.myBibliography.mockResolvedValue(Array.from({ length: 25 }, (_, i) => note(i, 2025)));
    renderWithIntl(<MyBibliographyPage />);

    expect(await screen.findByText("Note 0")).toBeInTheDocument();
    expect(screen.queryByText("Note 20")).toBeNull();
    expect(screen.getByText("Page 1 of 2")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: /Next/ }));
    expect(screen.getByText("Note 20")).toBeInTheDocument();
    expect(screen.getByText("21")).toBeInTheDocument();
  });

  it("searches the note text", async () => {
    api.users.myBibliography.mockResolvedValue([note(1, 2025), note(2, 2025)]);
    renderWithIntl(<MyBibliographyPage />);
    await screen.findByText("Note 1");

    await userEvent.type(screen.getByRole("searchbox"), "note 2");
    expect(screen.queryByText("Note 1")).toBeNull();
    expect(screen.getByText("Note 2")).toBeInTheDocument();
  });

  it("filters by the year of the citation date", async () => {
    api.users.myBibliography.mockResolvedValue([note(1, 2024), note(2, 2025), note(3, 2024)]);
    renderWithIntl(<MyBibliographyPage />);
    await screen.findByText("Note 1");

    await userEvent.selectOptions(screen.getByLabelText("Year"), "2024");
    expect(screen.getByText("Note 1")).toBeInTheDocument();
    expect(screen.getByText("Note 3")).toBeInTheDocument();
    expect(screen.queryByText("Note 2")).toBeNull();
  });

  it("returns to page 1 when a filter changes", async () => {
    api.users.myBibliography.mockResolvedValue(Array.from({ length: 25 }, (_, i) => note(i, 2025)));
    renderWithIntl(<MyBibliographyPage />);
    await screen.findByText("Note 0");
    await userEvent.click(screen.getByRole("button", { name: /Next/ }));
    await waitFor(() => expect(screen.getByText("Note 20")).toBeInTheDocument());

    await userEvent.selectOptions(screen.getByLabelText("Month"), "5");
    expect(screen.getByText("Note 0")).toBeInTheDocument();
    expect(screen.getByText("Page 1 of 2")).toBeInTheDocument();
  });
});
