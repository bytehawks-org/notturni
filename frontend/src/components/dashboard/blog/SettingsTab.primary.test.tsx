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
  extra_locales: ["en"],
  is_primary: false,
  deleted_at: null,
  is_paused: false,
  cover_image_url: null,
  cover_image_categories: [],
  cover_image_alt_text: "",
  cover_image_format: "panoramic",
  cover_image_focus_y: 20,
} as never;

beforeEach(() => vi.clearAllMocks());

describe("SettingsTab primary blog", () => {
  it("hides the delete action for the primary blog and explains why", async () => {
    renderWithIntl(<SettingsTab blog={{ ...(blog as object), is_primary: true } as never} canEdit onUpdated={vi.fn()} />);
    expect(await screen.findByText("The primary space of this site cannot be deleted.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete…" })).not.toBeInTheDocument();
  });

  it("keeps the delete action for a non-primary blog", async () => {
    renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    expect(await screen.findByRole("button", { name: "Delete…" })).toBeInTheDocument();
  });

  it("sends the chosen primary language in the PATCH and drops it from the secondary ones", async () => {
    vi.mocked(api.blogs.update).mockResolvedValue(blog as never);
    renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);

    fireEvent.change(await screen.findByLabelText("Primary language"), { target: { value: "en" } });
    await userEvent.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => expect(api.blogs.update).toHaveBeenCalledTimes(1));
    const payload = vi.mocked(api.blogs.update).mock.calls[0][2];
    expect(payload).toMatchObject({ default_locale: "en", extra_locales: [] });
  });
});
