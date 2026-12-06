import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { SettingsTab } from "@/components/dashboard/blog/SettingsTab";
import { renderWithIntl } from "@/test/render";

const flags = vi.hoisted(() => ({ isSolo: true, subdomainsEnabled: false }));
vi.mock("@/components/SiteConfigProvider", () => ({ useSiteFlags: () => flags }));
vi.mock("@/components/editor/CoverImageUpload", () => ({ CoverImageUpload: () => null }));
vi.mock("@/components/dashboard/blog/FaviconUpload", () => ({ FaviconUpload: () => null }));
vi.mock("@/components/dashboard/blog/FederationSharing", () => ({ FederationSharing: () => null }));
vi.mock("@/components/FillImage", () => ({ FillImage: () => null }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => null }));
vi.mock("@/lib/experimental", () => ({ useExperimentalFeatures: () => [] }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({ user: null, authFetch: async (fn: (token: string) => unknown) => fn("tok") }),
}));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: { blogs: { update: vi.fn(), members: vi.fn(async () => []), listCategories: vi.fn(async () => []) } },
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
  custom_domain: null,
  public_map_enabled: false,
  public_bibliography_enabled: true,
  public_media_enabled: true,
  public_links_enabled: true,
} as never;

describe("SettingsTab custom domain box", () => {
  beforeEach(() => {
    flags.isSolo = true;
  });

  it("hides the domain section and its sub-nav entry in solo", () => {
    const { container } = renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    expect(container.querySelector("#settings-domain")).toBeNull();
    expect(container.querySelector('a[href="#settings-domain"]')).toBeNull();
    // Other sections stay visible.
    expect(container.querySelector("#settings-identity")).not.toBeNull();
  });

  it("shows the domain section and its sub-nav entry in platform", () => {
    flags.isSolo = false;
    const { container } = renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    expect(container.querySelector("#settings-domain")).not.toBeNull();
    expect(container.querySelector('a[href="#settings-domain"]')).not.toBeNull();
    expect(screen.getByLabelText(/custom domain/i)).toBeInTheDocument();
  });
});
