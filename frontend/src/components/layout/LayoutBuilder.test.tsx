import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { LayoutBuilder, type LayoutBackend } from "@/components/layout/LayoutBuilder";
import type { PageLayout } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const notify = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/Toast", () => ({ useToast: () => notify }));

function backend(layout: PageLayout | null, over: Partial<LayoutBackend> = {}): LayoutBackend {
  return {
    get: vi.fn().mockResolvedValue({ page: "home", layout, snippets: [], updated_at: null }),
    save: vi.fn().mockImplementation(async (l: PageLayout) => ({ page: "home", layout: l, snippets: [], updated_at: "now" })),
    reset: vi.fn().mockResolvedValue(undefined),
    ...over,
  };
}

describe("LayoutBuilder", () => {
  it("starts from the default layout and saves it", async () => {
    const b = backend(null);
    renderWithIntl(<LayoutBuilder owner="space" backend={b} viewHref="/diario" />);
    await userEvent.click(await screen.findByRole("button", { name: "Start from the default layout" }));
    const main = screen.getByRole("list", { name: "Main column" });
    expect(within(main).getAllByRole("listitem").map((li) => li.textContent)).toEqual([
      expect.stringContaining("Space header"),
      expect.stringContaining("Categories"),
      expect.stringContaining("Posts"),
    ]);
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(b.save).toHaveBeenCalledTimes(1));
    expect(vi.mocked(b.save).mock.calls[0][0].aside.map((x) => x.type)).toEqual(["publications", "archive", "about", "newsletter"]);
    expect(notify).toHaveBeenCalledWith("Layout saved.");
  });

  it("adds, edits, moves and removes blocks", async () => {
    const b = backend({ main: [{ id: "divider-1", type: "divider" }], aside: [] });
    renderWithIntl(<LayoutBuilder owner="platform" backend={b} viewHref="/" />);
    const main = await screen.findByRole("list", { name: "Main column" });
    // the platform offers its own types, not the Space ones
    const selects = screen.getAllByRole("combobox", { name: "Block type" });
    const options = within(selects[0]).getAllByRole("option").map((o) => o.textContent);
    expect(options).toContain("Feed");
    expect(options).not.toContain("Space header");
    // a text block, opened for editing at once; empty text is refused before saving
    await userEvent.selectOptions(selects[0], "text");
    await userEvent.click(screen.getAllByRole("button", { name: "Add" })[0]);
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("A text block is empty.")).toBeInTheDocument();
    expect(b.save).not.toHaveBeenCalled();
    await userEvent.type(screen.getByLabelText("Text"), "Ciao");
    // move the text block above the divider
    await userEvent.click(within(main).getAllByRole("button", { name: "Move up" })[1]);
    expect(within(main).getAllByRole("listitem")[0].textContent).toContain("Ciao");
    await userEvent.click(within(main).getAllByRole("button", { name: "Remove" })[1]);
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(b.save).toHaveBeenCalled());
    expect(vi.mocked(b.save).mock.calls[0][0]).toEqual({ main: [{ id: "text-1", type: "text", markdown: "Ciao" }], aside: [] });
  });

  it("goes back to the default layout after a confirmation", async () => {
    const b = backend({ main: [{ id: "divider-1", type: "divider" }], aside: [] });
    vi.spyOn(window, "confirm").mockReturnValue(true);
    renderWithIntl(<LayoutBuilder owner="space" backend={b} viewHref="/diario" />);
    await userEvent.click(await screen.findByRole("button", { name: "Restore the default" }));
    await waitFor(() => expect(b.reset).toHaveBeenCalled());
    expect(await screen.findByText("The home page uses the default layout.")).toBeInTheDocument();
  });
});
