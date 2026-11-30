import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { NotesTab } from "@/components/dashboard/blog/NotesTab";
import { renderWithIntl } from "@/test/render";

vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { id: "u1", username: "foo" },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));

const api = vi.hoisted(() => ({ blogs: { listNotes: vi.fn() } }));
vi.mock("@/lib/api", () => {
  class ApiClientError extends Error {}
  return { ApiClientError, api };
});

/** Synthetic note, created on May 1st of the given year and never cited. */
const note = (i: number, year: number) => ({
  id: `n${i}`,
  content: `Note ${i}`,
  kind: "note" as const,
  url: null,
  title: null,
  author: null,
  source: null,
  issued: null,
  isbn: null,
  doi: null,
  page: null,
  created_at: `${year}-05-01T00:00:00Z`,
  updated_at: `${year}-05-01T00:00:00Z`,
  used_in: [],
  possible_duplicates: [],
});

beforeEach(() => {
  api.blogs.listNotes.mockReset();
});

describe("dashboard blog notes: pagination and filters", () => {
  it("pages 20 notes at a time", async () => {
    api.blogs.listNotes.mockResolvedValue(Array.from({ length: 25 }, (_, i) => note(i, 2025)));
    renderWithIntl(<NotesTab blogSlug="foo" canWrite={false} />);

    expect(await screen.findByText("Note 0")).toBeInTheDocument();
    expect(screen.queryByText("Note 20")).toBeNull();
    expect(screen.getByText("Page 1 of 2")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: /Next/ }));
    expect(screen.getByText("Note 20")).toBeInTheDocument();
  });

  it("filters the notes by text", async () => {
    api.blogs.listNotes.mockResolvedValue([note(1, 2025), note(2, 2025)]);
    renderWithIntl(<NotesTab blogSlug="foo" canWrite={false} />);
    await screen.findByText("Note 1");

    await userEvent.type(screen.getByRole("searchbox"), "note 2");
    expect(screen.queryByText("Note 1")).toBeNull();
    expect(screen.getByText("Note 2")).toBeInTheDocument();
  });

  it("returns to page 1 when a chip filter changes", async () => {
    api.blogs.listNotes.mockResolvedValue(Array.from({ length: 25 }, (_, i) => note(i, 2025)));
    renderWithIntl(<NotesTab blogSlug="foo" canWrite={false} />);
    await screen.findByText("Note 0");
    await userEvent.click(screen.getByRole("button", { name: /Next/ }));
    expect(screen.getByText("Note 20")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: /^Unused/ }));
    expect(screen.getByText("Note 0")).toBeInTheDocument();
    expect(screen.getByText("Page 1 of 2")).toBeInTheDocument();
  });
});
