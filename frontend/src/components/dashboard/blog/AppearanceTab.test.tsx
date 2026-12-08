import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));

import { AppearanceTab } from "@/components/dashboard/blog/AppearanceTab";
import { renderWithIntl } from "@/test/render";

const api = vi.hoisted(() => ({
  getConfig: vi.fn(),
  updateConfig: vi.fn(),
}));

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    accessToken: "tok",
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));

vi.mock("@/lib/api", () => ({
  api: { blogs: api },
}));

beforeEach(() => {
  api.getConfig.mockReset();
  api.updateConfig.mockReset();
  api.updateConfig.mockImplementation(async (_token: string, _slug: string, config: unknown) => config);
});

async function renderTab(config: Record<string, unknown>) {
  api.getConfig.mockResolvedValue(config);
  renderWithIntl(<AppearanceTab blogSlug="example-space" canEdit />);
  await screen.findByRole("radiogroup", { name: "Space home" });
}

describe("AppearanceTab home view card", () => {
  it("renders five radio tiles and marks the current view", async () => {
    await renderTab({ home_view: "featured" });
    const radios = within(screen.getByRole("radiogroup", { name: "Space home" })).getAllByRole("radio");
    expect(radios).toHaveLength(5);
    expect(screen.getByRole("radio", { name: /Featured/ })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("radio", { name: /List/ })).toHaveAttribute("aria-checked", "false");
  });

  it("selects the legacy magazine layout as masonry", async () => {
    await renderTab({ layout: "magazine" });
    expect(screen.getByRole("radio", { name: /Masonry/ })).toHaveAttribute("aria-checked", "true");
  });

  it("patches home_view when a tile is selected and saves it", async () => {
    await renderTab({ home_view: "list" });
    await userEvent.click(screen.getByRole("radio", { name: /Stream/ }));
    expect(screen.getByRole("radio", { name: /Stream/ })).toHaveAttribute("aria-checked", "true");

    await userEvent.click(screen.getByRole("button", { name: /save/i }));
    await waitFor(() => expect(api.updateConfig).toHaveBeenCalledTimes(1));
    const saved = api.updateConfig.mock.calls[0][2] as Record<string, unknown>;
    expect(saved.home_view).toBe("stream");
  });

  it("moves the selection with the arrow keys", async () => {
    await renderTab({ home_view: "list" });
    screen.getByRole("radio", { name: /List/ }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: /Masonry/ })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("radio", { name: /Masonry/ })).toHaveFocus();
  });

  it("shows the card style only for list", async () => {
    await renderTab({ home_view: "list" });
    expect(screen.getByText("Card style")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("radio", { name: /Masonry/ }));
    expect(screen.queryByText("Card style")).not.toBeInTheDocument();
    expect(screen.queryByText("Articles in the stream")).not.toBeInTheDocument();
  });

  it("writes layout from the list card style without changing home_view", async () => {
    await renderTab({ home_view: "list" });
    await userEvent.click(screen.getByRole("radio", { name: "Minimal" }));
    await userEvent.click(screen.getByRole("button", { name: /save/i }));
    await waitFor(() => expect(api.updateConfig).toHaveBeenCalledTimes(1));
    const saved = api.updateConfig.mock.calls[0][2] as Record<string, unknown>;
    expect(saved.layout).toBe("minimal");
    expect(saved.home_view).toBe("list");
  });

  it("shows the stream count only for stream and writes it as a number", async () => {
    await renderTab({ home_view: "stream" });
    expect(screen.getByText("Articles in the stream")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("radio", { name: "10" }));
    await userEvent.click(screen.getByRole("button", { name: /save/i }));
    await waitFor(() => expect(api.updateConfig).toHaveBeenCalledTimes(1));
    const saved = api.updateConfig.mock.calls[0][2] as Record<string, unknown>;
    expect(saved.stream_count).toBe(10);
  });
});
