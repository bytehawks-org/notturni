import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { type ManagerMedia } from "@/components/media/media-view";
import { type ManagerBlog, MediaManager, type MediaManagerProps } from "@/components/media/MediaManager";
import { renderWithIntl } from "@/test/render";

vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteFlags: () => ({ isSolo: false, subdomainsEnabled: true }) }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));

// Synthetic fixtures only: example.com URLs and generic names.
const media = (id: string, over: Partial<ManagerMedia> = {}): ManagerMedia => ({
  id,
  url: `https://example.com/files/${id}.png`,
  content_type: "image/png",
  size_bytes: 2048,
  alt_text: `alt-${id}`,
  title: "",
  caption: null,
  categories: [],
  is_sensitive: false,
  uploader_username: "foo",
  created_at: "2026-01-01T00:00:00Z",
  used_in: [],
  blog_slug: "foo",
  blog_title: "Foo",
  ...over,
});

const writable: ManagerBlog[] = [{ slug: "foo", title: "Foo", writable: true }];

/** 30 unused images: two pages of 24 and 6 items. */
const manyItems = () => Array.from({ length: 30 }, (_, i) => media(`m${i}`));

function setup(over: Partial<MediaManagerProps> = {}) {
  const props: MediaManagerProps = {
    scope: "blog",
    items: manyItems(),
    error: null,
    blogs: writable,
    onSave: vi.fn(async () => undefined),
    onDelete: vi.fn(async () => undefined),
    onBulkDelete: vi.fn(async () => ({ deleted: [], blocked: [] })),
    onUpload: vi.fn(async () => undefined),
    ...over,
  };
  renderWithIntl(<MediaManager {...props} />);
  return props;
}

describe("MediaManager: pagination", () => {
  it("shows 24 images per page and moves to the next page", async () => {
    setup();
    expect(screen.getAllByRole("checkbox", { name: /^Select / })).toHaveLength(24);
    expect(screen.getByText("Page 1 of 2")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /Next/ }));
    expect(screen.getByText("Page 2 of 2")).toBeInTheDocument();
    expect(screen.getAllByRole("checkbox", { name: /^Select / })).toHaveLength(6);
    expect(screen.queryByAltText("alt-m0")).toBeNull();
  });

  it("returns to page 1 when the month filter changes", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: /Next/ }));
    await userEvent.selectOptions(screen.getByLabelText("Month"), "1");
    expect(screen.getByText("Page 1 of 2")).toBeInTheDocument();
    expect(screen.getByAltText("alt-m0")).toBeInTheDocument();
  });

  it("filters by the first usage date when there is one, else by the upload date", async () => {
    setup({
      items: [
        media("a", { created_at: "2025-03-10T00:00:00Z", first_used_at: "2026-05-01T00:00:00Z" }),
        media("b", { created_at: "2026-03-10T00:00:00Z" }),
      ],
    });
    // the upload year of "a" (2025) is not offered: its usage date wins
    expect(within(screen.getByLabelText("Year")).queryByRole("option", { name: "2025" })).toBeNull();
    await userEvent.selectOptions(screen.getByLabelText("Year"), "2026");
    await userEvent.selectOptions(screen.getByLabelText("Month"), "5");
    expect(screen.getByAltText("alt-a")).toBeInTheDocument();
    expect(screen.queryByAltText("alt-b")).toBeNull();
  });

  it("filters by year and month and hides images outside the period", async () => {
    setup({ items: [media("a", { created_at: "2025-03-10T00:00:00Z" }), media("b", { created_at: "2026-03-10T00:00:00Z" })] });
    await userEvent.selectOptions(screen.getByLabelText("Year"), "2025");
    expect(screen.getByAltText("alt-a")).toBeInTheDocument();
    expect(screen.queryByAltText("alt-b")).toBeNull();
    await userEvent.selectOptions(screen.getByLabelText("Year"), "");
    await userEvent.selectOptions(screen.getByLabelText("Month"), "3");
    expect(screen.getByAltText("alt-a")).toBeInTheDocument();
    expect(screen.getByAltText("alt-b")).toBeInTheDocument();
  });
});

describe("MediaManager: safe bulk selection", () => {
  it("selects only the visible page and deletes only those ids", async () => {
    const onBulkDelete = vi.fn<(blogSlug: string, ids: string[]) => Promise<{ deleted: string[]; blocked: [] }>>(async () => ({
      deleted: [],
      blocked: [],
    }));
    setup({ onBulkDelete });
    await userEvent.click(screen.getByRole("button", { name: "Select unused" }));
    await userEvent.click(screen.getByRole("button", { name: "Delete selected (24)" }));
    await userEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Confirm" }));

    const [, ids] = onBulkDelete.mock.calls[0] ?? [];
    if (!ids) throw new Error("onBulkDelete was not called");
    expect(ids).toHaveLength(24);
    expect(ids).toContain("m0");
    expect(ids).not.toContain("m24");
  });

  it("clears the selection when the page changes", async () => {
    setup();
    await userEvent.click(screen.getByRole("checkbox", { name: "Select m0.png" }));
    expect(screen.getByRole("button", { name: "Delete selected (1)" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /Next/ }));
    expect(screen.queryByRole("button", { name: /Delete selected/ })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: /Previous/ }));
    expect(screen.getByRole("checkbox", { name: "Select m0.png" })).not.toBeChecked();
  });

  it("clears the selection when the search changes", async () => {
    setup();
    await userEvent.click(screen.getByRole("checkbox", { name: "Select m0.png" }));
    await userEvent.type(screen.getByRole("searchbox"), "m1");
    expect(screen.queryByRole("button", { name: /Delete selected/ })).toBeNull();
  });
});

describe("MediaManager: search over tags", () => {
  it("finds an image by an inherited tag, and shows the tag read-only", async () => {
    setup({ items: [media("a", { inherited_tags: ["seaside"] }), media("b")] });
    await userEvent.type(screen.getByRole("searchbox"), "seaside");
    expect(screen.getByAltText("alt-a")).toBeInTheDocument();
    expect(screen.queryByAltText("alt-b")).toBeNull();
    await userEvent.click(screen.getByAltText("alt-a"));
    expect(screen.getByRole("list", { name: "Tags of the posts that use it (read-only)" })).toHaveTextContent("seaside");
  });
});

describe("MediaManager: image tags", () => {
  it("adds up to 5 tags with Enter, then blocks the input", async () => {
    setup({ items: [media("a")] });
    await userEvent.click(screen.getByAltText("alt-a"));
    const input = screen.getByLabelText("Tags");
    await userEvent.type(input, "Alpha{Enter}Beta{Enter}Gamma{Enter}Delta{Enter}Epsilon{Enter}Zeta{Enter}");
    expect(screen.getByRole("list", { name: "Image tags" }).querySelectorAll("li")).toHaveLength(5);
    expect(screen.getByLabelText("Tags")).toBeDisabled();
    expect(screen.getByPlaceholderText("Limit of 5 tags reached")).toBeInTheDocument();
  });

  it("removes a tag and sends the new tag list on save", async () => {
    const props = setup({ items: [media("a")] });
    await userEvent.click(screen.getByAltText("alt-a"));
    await userEvent.type(screen.getByLabelText("Tags"), "Alpha{Enter}Beta{Enter}");
    await userEvent.click(screen.getByRole("button", { name: "Remove the tag alpha" }));
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(props.onSave).toHaveBeenCalledWith(expect.objectContaining({ id: "a" }), expect.objectContaining({ tags: ["beta"] }));
  });

  it("does not send tags when they did not change", async () => {
    const props = setup({ items: [media("a", { tags: ["sea"] })] });
    await userEvent.click(screen.getByAltText("alt-a"));
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(vi.mocked(props.onSave).mock.calls[0]?.[1]).not.toHaveProperty("tags");
  });
});
