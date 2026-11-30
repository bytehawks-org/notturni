import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { SettingsTab } from "@/components/dashboard/blog/SettingsTab";
import { api } from "@/lib/api";
import { renderWithIntl } from "@/test/render";

vi.mock("@/components/editor/CoverImageUpload", () => ({ CoverImageUpload: () => null }));
vi.mock("@/components/dashboard/blog/FaviconUpload", () => ({ FaviconUpload: () => null }));
vi.mock("@/components/dashboard/blog/FederationSharing", () => ({ FederationSharing: () => null }));
vi.mock("@/components/FillImage", () => ({ FillImage: () => null }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => null }));
vi.mock("@/lib/experimental", () => ({ useExperimentalFeatures: () => [] }));
vi.mock("@/lib/auth-context", () => {
  // Stable identity, as in the real provider.
  const authFetch = async (fn: (token: string) => unknown) => fn("tok");
  return { useAuth: () => ({ user: null, authFetch }) };
});
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: { blogs: { mediaLibrary: vi.fn(), editMedia: vi.fn(), get: vi.fn(), listCategories: vi.fn(async () => []) } },
}));

const url = "https://example.com/cover.png";
const blog = {
  slug: "foo",
  title: "Foo",
  kind: "blog",
  visibility: "public",
  extra_locales: [],
  cover_image_url: url,
  cover_image_categories: [],
  cover_image_alt_text: "",
  cover_image_format: "panoramic",
  cover_image_focus_y: 20,
} as never;

const library = (content_type: string) => ({ items: [{ id: "m1", url, content_type, alt_text: "A" }], total_bytes: 1 }) as never;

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
beforeEach(() => vi.clearAllMocks());

describe("SettingsTab cover editor", () => {
  it("saves the copy as cover and applies the reloaded blog", async () => {
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
    vi.mocked(api.blogs.mediaLibrary).mockResolvedValue(library("image/png"));
    const updated = { ...(blog as object), cover_image_url: "https://example.com/copy.png", cover_image_focus_y: 50 } as never;
    vi.mocked(api.blogs.get).mockResolvedValue(updated);
    const onUpdated = vi.fn();
    renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={onUpdated} />);

    await userEvent.click(await screen.findByRole("button", { name: "Edit cover image" }));
    fireEvent.load(screen.getByTestId("editor-source"));
    await userEvent.click(screen.getByRole("button", { name: "Rotate right" }));
    await userEvent.click(screen.getByRole("button", { name: "Save copy" }));

    expect(api.blogs.editMedia).toHaveBeenCalledWith("tok", "foo", "m1", { rotate: 90, use_as_cover: true });
    await waitFor(() => expect(onUpdated).toHaveBeenCalledWith(updated));
    expect(screen.getByLabelText("Vertical focus")).toHaveValue("50");
  });

  it("does not offer the editor for a GIF cover", async () => {
    vi.mocked(api.blogs.mediaLibrary).mockResolvedValue(library("image/gif"));
    renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    await waitFor(() => expect(api.blogs.mediaLibrary).toHaveBeenCalled());
    expect(screen.queryByRole("button", { name: "Edit cover image" })).toBeNull();
  });
});
