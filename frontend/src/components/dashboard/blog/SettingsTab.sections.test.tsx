import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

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
  const authFetch = async (fn: (token: string) => unknown) => fn("tok");
  return { useAuth: () => ({ user: null, authFetch }) };
});
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: {
    blogs: {
      update: vi.fn(),
      members: vi.fn(async () => []),
      listCategories: vi.fn(async () => []),
    },
  },
}));

// Synthetic blog data only.
const blog = {
  slug: "foo",
  title: "Foo",
  kind: "blog",
  visibility: "public",
  display_mode: "feed",
  comments_mode: "everyone",
  default_locale: "it",
  extra_locales: [],
  is_primary: false,
  deleted_at: null,
  is_paused: false,
  cover_image_url: null,
  cover_image_categories: [],
  cover_image_alt_text: "",
  cover_image_format: "panoramic",
  cover_image_focus_y: 20,
  public_map_enabled: false,
  public_bibliography_enabled: true,
  public_media_enabled: true,
  public_links_enabled: true,
} as never;

describe("SettingsTab section toggles", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("shows the bibliography, media and link toggles with the saved values", async () => {
    renderWithIntl(<SettingsTab blog={{ ...(blog as object), public_media_enabled: false } as never} canEdit onUpdated={vi.fn()} />);
    expect(await screen.findByRole("switch", { name: "Bibliography" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("switch", { name: "Media" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("switch", { name: "Links" })).toHaveAttribute("aria-checked", "true");
  });

  it("sends the three section flags in the PATCH after a toggle change", async () => {
    vi.mocked(api.blogs.update).mockResolvedValue(blog as never);
    renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);

    fireEvent.click(await screen.findByRole("switch", { name: "Links" }));
    await userEvent.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => expect(api.blogs.update).toHaveBeenCalledTimes(1));
    const payload = vi.mocked(api.blogs.update).mock.calls[0][2];
    expect(payload).toMatchObject({
      public_bibliography_enabled: true,
      public_media_enabled: true,
      public_links_enabled: false,
    });
  });
});
