import { fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

import { type ManagerMedia } from "@/components/media/media-view";
import { type ManagerBlog, MediaManager, type MediaManagerProps } from "@/components/media/MediaManager";
import { renderWithIntl } from "@/test/render";

vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteFlags: () => ({ isSolo: false, subdomainsEnabled: true }) }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));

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

const usedBy = [{ kind: "post" as const, title: "Hello", link: "/p/hello", post_id: "p1", post_slug: "hello", post_title: "Hello", permalink: "/p/hello" }];
const writable: ManagerBlog[] = [{ slug: "foo", title: "Foo", writable: true }];

function setup(over: Partial<MediaManagerProps> = {}) {
  const props: MediaManagerProps = {
    scope: "blog",
    items: [media("a"), media("b", { used_in: usedBy }), media("c", { is_sensitive: true, title: "Sunset" })],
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

describe("MediaManager: locked media", () => {
  it("shows the lock badge, and cannot be selected or deleted", async () => {
    setup();
    await userEvent.click(screen.getByAltText("alt-b"));
    expect(screen.getByText("In use")).toBeInTheDocument();
    // The checkbox of the locked file is disabled; the unused one is not.
    expect(screen.getByRole("checkbox", { name: "Select b.png" })).toBeDisabled();
    expect(screen.getByRole("checkbox", { name: "Select a.png" })).toBeEnabled();
    // The delete action is absent from the enabled set and gives the reason.
    expect(screen.getByRole("button", { name: "Delete" })).toBeDisabled();
    expect(screen.getAllByText("In use: remove it from the content first").length).toBeGreaterThan(0);
  });

  it("does not select a locked file with the Select unused action", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Select unused" }));
    expect(screen.getByRole("checkbox", { name: "Select a.png" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Select c.png" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Select b.png" })).not.toBeChecked();
  });
});

describe("MediaManager: filters and search", () => {
  it("filters by search text over title, alt text and file name", async () => {
    setup();
    await userEvent.type(screen.getByRole("searchbox"), "sunset");
    expect(screen.queryByAltText("alt-a")).toBeNull();
    expect(screen.getByAltText("alt-c")).toBeInTheDocument();
  });

  it("applies the no-alt filter chip", async () => {
    setup({ items: [media("a", { alt_text: "" }), media("b")] });
    await userEvent.click(screen.getByRole("button", { name: "No alt" }));
    // Row selection checkboxes only, found by their accessible name.
    expect(screen.getAllByRole("checkbox", { name: /^Select / })).toHaveLength(1);
    expect(screen.queryByAltText("alt-b")).toBeNull();
  });
});

describe("MediaManager: metadata save", () => {
  it("sends the edited alt text, title, caption and categories", async () => {
    const props = setup();
    await userEvent.click(screen.getByAltText("alt-a"));
    const alt = screen.getByLabelText(/Alt text/);
    await userEvent.clear(alt);
    await userEvent.type(alt, "A new description");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(props.onSave).toHaveBeenCalledWith(expect.objectContaining({ id: "a" }), {
      alt_text: "A new description",
      title: "",
      caption: "",
      categories: [],
    });
  });

  it("does not allow saving an empty alt text", async () => {
    setup();
    await userEvent.click(screen.getByAltText("alt-a"));
    await userEvent.clear(screen.getByLabelText(/Alt text/));
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
  });
});

describe("MediaManager: bulk delete", () => {
  it("deletes the selected unused files and reports the blocked ones", async () => {
    const onBulkDelete = vi.fn(async () => ({
      deleted: ["a"],
      blocked: [{ id: "c", reason: "in_use" as const, used_in: [] }],
    }));
    setup({ onBulkDelete });
    await userEvent.click(screen.getByRole("button", { name: "Select unused" }));
    await userEvent.click(screen.getByRole("button", { name: "Delete selected (2)" }));
    const dialog = screen.getByRole("alertdialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Confirm" }));

    expect(onBulkDelete).toHaveBeenCalledWith("foo", ["a", "c"]);
    expect(await screen.findByText("1 deleted, 1 not deleted.")).toBeInTheDocument();
    expect(screen.getByText("c.png: in use")).toBeInTheDocument();
  });

  it("does not call the API when nothing is selected", async () => {
    const onBulkDelete = vi.fn(async () => ({ deleted: [], blocked: [] }));
    setup({ onBulkDelete });
    expect(screen.queryByRole("button", { name: /Delete selected/ })).toBeNull();
    expect(onBulkDelete).not.toHaveBeenCalled();
  });
});

describe("MediaManager: image editor", () => {
  // jsdom has no modal dialog: minimal stubs.
  const proto = HTMLDialogElement.prototype;
  const original = { showModal: proto.showModal, close: proto.close };
  beforeAll(() => {
    proto.showModal = function (this: HTMLDialogElement) {
      this.open = true;
    };
    proto.close = function (this: HTMLDialogElement) {
      this.open = false;
    };
  });
  afterAll(() => Object.assign(proto, original));
  const edit = () => screen.queryByRole("button", { name: "Edit image" });

  it.each([
    ["a GIF", { content_type: "image/gif" }],
    ["an imported row without a stored file", { content_type: "", size_bytes: 0 }],
  ])("is hidden for %s", async (_, over) => {
    setup({ items: [media("a", over)], onEdit: vi.fn() });
    await userEvent.click(screen.getByAltText("alt-a"));
    expect(edit()).toBeNull();
  });

  it("is hidden in a blog the viewer cannot write", async () => {
    setup({ blogs: [{ slug: "foo", title: "Foo", writable: false }], onEdit: vi.fn() });
    await userEvent.click(screen.getByAltText("alt-a"));
    expect(edit()).toBeNull();
  });

  it("opens the editor, and Escape closes only the editor", async () => {
    setup({ onEdit: vi.fn() });
    await userEvent.click(screen.getByAltText("alt-a"));
    await userEvent.click(edit()!);
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("complementary", { name: "File details" })).toBeInTheDocument();
  });
});
