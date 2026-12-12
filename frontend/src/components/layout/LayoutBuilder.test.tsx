import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { LayoutBuilder, LayoutPages, withPreview, type LayoutBackend, type PreviewHref } from "@/components/layout/LayoutBuilder";
import type { PageLayout } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const notify = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/Toast", () => ({ useToast: () => notify }));

function backend(layout: PageLayout | null, over: Partial<LayoutBackend> = {}): LayoutBackend {
  return {
    get: vi.fn().mockResolvedValue({ page: "home", layout, snippets: [], updated_at: null }),
    save: vi.fn().mockImplementation(async (page: string, l: PageLayout) => ({ page, layout: l, snippets: [], updated_at: "now" })),
    reset: vi.fn().mockResolvedValue(undefined),
    preview: vi.fn().mockResolvedValue({ token: "a".repeat(64), expires_in: 600, html: null, text: null }),
    ...over,
  };
}

const href: PreviewHref = (page, token) => withPreview(page === "home" ? "/diario" : `/diario?category=x`, token);

describe("LayoutBuilder", () => {
  it("starts from the default layout and saves it", async () => {
    const b = backend(null);
    renderWithIntl(<LayoutBuilder owner="space" backend={b} href={href} />);
    await userEvent.click(await screen.findByRole("button", { name: "Start from the default layout" }));
    const main = screen.getByRole("list", { name: "Main column" });
    expect(within(main).getAllByRole("listitem").map((li) => li.textContent)).toEqual([
      expect.stringContaining("Space header"),
      expect.stringContaining("Categories"),
      expect.stringContaining("Posts"),
    ]);
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(b.save).toHaveBeenCalledTimes(1));
    expect(vi.mocked(b.save).mock.calls[0][1].aside.map((x) => x.type)).toEqual(["publications", "archive", "about", "newsletter"]);
    expect(notify).toHaveBeenCalledWith("Layout saved.");
  });

  it("adds, edits, moves and removes blocks", async () => {
    const b = backend({ main: [{ id: "divider-1", type: "divider" }], aside: [] });
    renderWithIntl(<LayoutBuilder owner="platform" backend={b} href={href} />);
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
    expect(vi.mocked(b.save).mock.calls[0][1]).toEqual({ main: [{ id: "text-1", type: "text", markdown: "Ciao" }], aside: [] });
  });

  it("goes back to the default layout after a confirmation", async () => {
    const b = backend({ main: [{ id: "divider-1", type: "divider" }], aside: [] });
    vi.spyOn(window, "confirm").mockReturnValue(true);
    renderWithIntl(<LayoutBuilder owner="space" backend={b} href={href} />);
    await userEvent.click(await screen.findByRole("button", { name: "Restore the default" }));
    await waitFor(() => expect(b.reset).toHaveBeenCalled());
    expect(await screen.findByText("This page uses the default layout.")).toBeInTheDocument();
  });

  it("keeps the newsletter to one column of email blocks around the content", async () => {
    const b = backend(null);
    renderWithIntl(<LayoutBuilder owner="space" page="newsletter" backend={b} href={href} />);
    await userEvent.click(await screen.findByRole("button", { name: "Start from the default layout" }));
    expect(screen.queryByRole("list", { name: "Side column" })).not.toBeInTheDocument();
    const options = within(screen.getByRole("combobox", { name: "Block type" }))
      .getAllByRole("option")
      .map((o) => o.textContent);
    expect(options).toEqual(["Page content", "Text", "Posts", "Image", "Button", "Divider"]);
    // the content block is unique: once present it cannot be added again
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Block type" }), "content");
    expect(screen.getByRole("button", { name: "Add" })).toBeDisabled();
    // without the content block the page is refused before saving
    await userEvent.click(screen.getByRole("button", { name: "Remove" }));
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Block type" }), "divider");
    await userEvent.click(screen.getByRole("button", { name: "Add" }));
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("This page needs the Page content block.")).toBeInTheDocument();
    expect(b.save).not.toHaveBeenCalled();
  });

  it("shows a live preview of the draft", async () => {
    const b = backend({ main: [{ id: "divider-1", type: "divider" }], aside: [] });
    renderWithIntl(<LayoutBuilder owner="space" backend={b} href={href} />);
    await userEvent.click(await screen.findByRole("button", { name: "Live preview" }));
    await waitFor(() => expect(b.preview).toHaveBeenCalledWith("home", { main: [{ id: "divider-1", type: "divider" }], aside: [] }));
    const frame = await screen.findByTitle("Preview");
    expect(frame.getAttribute("src")).toBe(`/diario?layout_preview=${"a".repeat(64)}`);
  });

  it("shows the newsletter email of the preview in a sandboxed frame", async () => {
    const b = backend(
      { main: [{ id: "content-1", type: "content" }], aside: [] },
      { preview: vi.fn().mockResolvedValue({ token: "b".repeat(64), expires_in: 600, html: "<p>Corpo</p>", text: "Corpo" }) },
    );
    renderWithIntl(<LayoutBuilder owner="platform" page="newsletter" backend={b} href={href} />);
    await userEvent.click(await screen.findByRole("button", { name: "Live preview" }));
    const frame = await screen.findByTitle("Preview");
    expect(frame.getAttribute("sandbox")).toBe("");
    expect(frame.getAttribute("srcdoc")).toContain("<p>Corpo</p>");
    await userEvent.click(screen.getByLabelText("Show the text version"));
    expect(screen.getByText("Corpo")).toBeInTheDocument();
  });

  it("switches between the pages of the owner", async () => {
    const b = backend(null);
    renderWithIntl(<LayoutPages owner="platform" backend={b} href={href} />);
    const tabs = await screen.findAllByRole("tab");
    expect(tabs.map((t) => t.textContent)).toEqual(["Home", "Spaces", "Users", "Tag", "Category", "Newsletter"]);
    await userEvent.click(screen.getByRole("tab", { name: "Users" }));
    await waitFor(() => expect(b.get).toHaveBeenLastCalledWith("users"));
  });
});
