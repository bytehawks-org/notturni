import { act, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { FederatedResults } from "@/components/search/FederatedResults";
import { api } from "@/lib/api";
import en from "@/messages/en.json";
import { renderWithIntl } from "@/test/render";
import type { FederationSearchItem, FederationSearchPage } from "@/lib/types";

vi.mock("@/lib/api", () => ({ api: { federation: { search: vi.fn() } } }));

const search = vi.mocked(api.federation.search);
const item = (id: string, extra: Partial<FederationSearchItem> = {}): FederationSearchItem => ({
  source: "peer.example.com",
  id,
  space: { id: "s", slug: "foo", title: "Foo space", kind: "blog" },
  title: `Title ${id}`,
  excerpt: "Excerpt",
  author_display_name: "Author",
  locale: "en",
  published_at: "2026-01-01T00:00:00Z",
  url: `https://peer.example.com/foo/${id}`,
  ...extra,
});
const page = (items: FederationSearchItem[], extra: Partial<FederationSearchPage> = {}): FederationSearchPage => ({
  items,
  next_cursor: null,
  partial: [],
  ...extra,
});
const flush = () => act(async () => {});

beforeEach(() => vi.resetAllMocks());

describe("FederatedResults", () => {
  it("shows the source, the hint and an external link", async () => {
    search.mockResolvedValue(page([item("a")]));
    renderWithIntl(<FederatedResults query="foo" />);
    const link = await screen.findByRole("link", { name: "Title a" });
    expect(link).toHaveAttribute("href", "https://peer.example.com/foo/a");
    expect(link).toHaveAttribute("rel", "noopener noreferrer nofollow ugc");
    expect(screen.getByText("Source: peer.example.com")).toBeInTheDocument();
    expect(screen.getByText(en.FederatedSearch.hint)).toBeInTheDocument();
    expect(screen.queryByRole("status")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it.each([new Error("404"), new TypeError("network")])("renders nothing on error (%s)", async (error) => {
    search.mockRejectedValue(error);
    const { container } = renderWithIntl(<FederatedResults query="foo" />);
    await flush();
    expect(container).toBeEmptyDOMElement();
  });

  it("renders nothing without results", async () => {
    search.mockResolvedValue(page([]));
    const { container } = renderWithIntl(<FederatedResults query="foo" />);
    await flush();
    expect(container).toBeEmptyDOMElement();
  });

  it("names the instances that did not answer", async () => {
    search.mockResolvedValue(page([], { partial: ["slow.example.com"] }));
    renderWithIntl(<FederatedResults query="foo" />);
    expect(await screen.findByRole("status")).toHaveTextContent("slow.example.com");
  });

  it.each(["javascript:alert(1)", "data:text/html,x", "/relative", "ftp://peer.example.com/a"])(
    "does not link the unsafe URL %s and renders markup as text",
    async (url) => {
      search.mockResolvedValue(page([item("a", { url, title: "<img src=x>" })]));
      const { container } = renderWithIntl(<FederatedResults query="foo" />);
      expect(await screen.findByText("<img src=x>")).toBeInTheDocument();
      expect(screen.queryByRole("link")).toBeNull();
      expect(container.querySelector("img")).toBeNull();
    }
  );

  it("loads more with the cursor and appends without duplicates", async () => {
    search
      .mockResolvedValueOnce(page([item("a")], { next_cursor: "c1" }))
      .mockResolvedValueOnce(page([item("a"), item("b")]));
    renderWithIntl(<FederatedResults query="foo" />);
    await userEvent.click(await screen.findByRole("button", { name: "Load more" }));
    await screen.findByText("Title b");
    expect(search.mock.calls[1][1]?.cursor).toBe("c1");
    expect(screen.getAllByRole("link")).toHaveLength(2);
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("keeps the results and allows a retry when loading more fails", async () => {
    search.mockResolvedValueOnce(page([item("a")], { next_cursor: "c1" })).mockRejectedValueOnce(new Error("429"));
    renderWithIntl(<FederatedResults query="foo" />);
    await userEvent.click(await screen.findByRole("button", { name: "Load more" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(en.FederatedSearch.loadError);
    expect(screen.getByText("Title a")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Load more" })).toBeEnabled();
  });

  it("drops old results on a new query and ignores the late answer", async () => {
    let resolveOld!: (value: FederationSearchPage) => void;
    search
      .mockResolvedValueOnce(page([item("a")], { next_cursor: "c1" }))
      .mockReturnValueOnce(new Promise((resolve) => (resolveOld = resolve)))
      .mockResolvedValueOnce(page([item("new")]));
    const { rerender } = renderWithIntl(<FederatedResults query="old" />);
    await userEvent.click(await screen.findByRole("button", { name: "Load more" }));
    const oldSignal = search.mock.calls[1][1]?.signal;
    rerender(<FederatedResults query="new" />);
    expect(screen.queryByText("Title a")).toBeNull();
    await screen.findByText("Title new");
    await act(async () => resolveOld(page([item("late")])));
    expect(oldSignal?.aborted).toBe(true);
    expect(screen.queryByText("Title late")).toBeNull();
    expect(screen.getByText("Title new")).toBeInTheDocument();
  });
});
