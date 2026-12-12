import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { SettingsTab } from "@/components/dashboard/blog/SettingsTab";
import { renderWithIntl } from "@/test/render";

const flags = vi.hoisted(() => ({ isSolo: true, subdomainsEnabled: false, domainsModule: true }));
const domainState = vi.hoisted(() => ({ current: null as unknown }));
vi.mock("@/components/SiteConfigProvider", () => ({
  useModule: (name: string) => name !== "custom_domains" || flags.domainsModule,
  useModules: () => () => true,
  useSiteFlags: () => flags,
}));
vi.mock("@/components/editor/CoverImageUpload", () => ({ CoverImageUpload: () => null }));
vi.mock("@/components/dashboard/blog/FaviconUpload", () => ({ FaviconUpload: () => null }));
vi.mock("@/components/dashboard/blog/FederationSharing", () => ({ FederationSharing: () => null }));
vi.mock("@/components/FillImage", () => ({ FillImage: () => null }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => null }));
vi.mock("@/lib/experimental", () => ({ useExperimentalFeatures: () => [] }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({ user: { id: "u1", username: "anna" }, authFetch: async (fn: (token: string) => unknown) => fn("tok") }),
}));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: {
    users: { profile: vi.fn(async () => ({ native_language: "it", fallback_languages: [] })) },
    blogs: {
      update: vi.fn(),
      members: vi.fn(async () => []),
      listCategories: vi.fn(async () => []),
      domain: { get: vi.fn(async () => domainState.current) },
    },
  },
}));

// Synthetic blog data only.
const blog = {
  slug: "foo",
  title: "Foo",
  owner_id: "u1",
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
    flags.domainsModule = true;
  });

  it("hides the domain section in platform when the custom_domains module is off", () => {
    flags.isSolo = false;
    flags.domainsModule = false;
    const { container } = renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    expect(container.querySelector("#settings-domain")).toBeNull();
    expect(container.querySelector('a[href="#settings-domain"]')).toBeNull();
  });

  it("hides the domain section and its sub-nav entry in solo", () => {
    const { container } = renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    expect(container.querySelector("#settings-domain")).toBeNull();
    expect(container.querySelector('a[href="#settings-domain"]')).toBeNull();
    // Other sections stay visible.
    expect(container.querySelector("#settings-identity")).not.toBeNull();
  });

  it("shows the domain section and its sub-nav entry in platform", async () => {
    flags.isSolo = false;
    const { container } = renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    expect(container.querySelector("#settings-domain")).not.toBeNull();
    expect(container.querySelector('a[href="#settings-domain"]')).not.toBeNull();
    expect(await screen.findByLabelText(/^domain$/i)).toBeInTheDocument();
  });

  it("shows the DNS records of a pending domain to the owner", async () => {
    flags.isSolo = false;
    domainState.current = {
      domain: "foo.example.com",
      status: "pending",
      txt_record_name: "_notturni-challenge.foo.example.com",
      txt_record_value: "notturni-verify=abc",
      cname_target: "foo.example.eu",
      active: false,
      verified_at: null,
    };
    renderWithIntl(<SettingsTab blog={blog} canEdit onUpdated={vi.fn()} />);
    expect(await screen.findByText("_notturni-challenge.foo.example.com")).toBeInTheDocument();
    expect(screen.getByText("notturni-verify=abc")).toBeInTheDocument();
    expect(screen.getByText("foo.example.eu")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /verify dns/i })).toBeInTheDocument();
    domainState.current = null;
  });
});
