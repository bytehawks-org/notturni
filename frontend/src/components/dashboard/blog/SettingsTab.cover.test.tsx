import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { SettingsTab } from "@/components/dashboard/blog/SettingsTab";
import { api } from "@/lib/api";
import { renderWithIntl } from "@/test/render";

vi.mock("@/components/editor/CoverImageUpload", () => ({ CoverImageUpload: () => null }));
vi.mock("@/components/dashboard/blog/FaviconUpload", () => ({ FaviconUpload: () => null }));
vi.mock("@/components/dashboard/blog/FederationSharing", () => ({ FederationSharing: () => null }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => null }));
vi.mock("@/lib/experimental", () => ({ useExperimentalFeatures: () => [] }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: null,
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: {
    blogs: {
      updateCoverImageLayout: vi.fn(async () => ({})),
      update: vi.fn(),
      listCategories: vi.fn(async () => []),
    },
  },
}));

const blog = {
  slug: "notturni",
  title: "Diario",
  subtitle: null,
  description: null,
  kind: "blog",
  visibility: "public",
  display_mode: "feed",
  comments_mode: "everyone",
  mentions_enabled: true,
  static_pages_enabled: false,
  public_map_enabled: false,
  search_indexing_enabled: true,
  ai_crawling_enabled: false,
  default_author_display_name: null,
  extra_locales: [],
  cover_image_url: "https://example.com/cover.png",
  cover_image_is_sensitive: false,
  cover_image_categories: [],
  cover_image_alt_text: "",
  cover_image_format: "panoramic",
  cover_image_focus_y: 50,
  favicon_url: null,
} as never;

beforeEach(() => {
  vi.mocked(api.blogs.updateCoverImageLayout).mockClear();
});

describe("SettingsTab cover format and focus", () => {
  it("sends the chosen format as a PATCH with only the format key", async () => {
    renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    fireEvent.click(screen.getByRole("radio", { name: "Tall" }));
    await waitFor(() => expect(api.blogs.updateCoverImageLayout).toHaveBeenCalledTimes(1));
    expect(vi.mocked(api.blogs.updateCoverImageLayout).mock.calls[0][2]).toEqual({ format: "tall" });
  });

  it("sends the focus only when the slider is released, as focus_y", async () => {
    renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    const slider = screen.getByLabelText("Vertical focus");
    fireEvent.change(slider, { target: { value: "20" } });
    expect(api.blogs.updateCoverImageLayout).not.toHaveBeenCalled();
    fireEvent.pointerUp(slider);
    await waitFor(() => expect(api.blogs.updateCoverImageLayout).toHaveBeenCalledTimes(1));
    expect(vi.mocked(api.blogs.updateCoverImageLayout).mock.calls[0][2]).toEqual({ focus_y: 20 });
  });

  it("does not send a focus update when the value did not change", () => {
    renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    fireEvent.pointerUp(screen.getByLabelText("Vertical focus"));
    expect(api.blogs.updateCoverImageLayout).not.toHaveBeenCalled();
  });
});
