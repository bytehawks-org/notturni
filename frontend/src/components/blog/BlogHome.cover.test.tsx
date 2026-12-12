import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({ getTranslations: () => Promise.resolve((key: string) => key) }));
vi.mock("@/components/blog/BlogPageShell", () => ({
  BlogPageShell: ({ children }: { children: React.ReactNode }) => <>{children}</>,
  blogLayout: () => "list",
}));
vi.mock("@/components/blog/PostHeaderActions", () => ({ BlogHeaderActions: () => null }));
vi.mock("@/components/shell/BlogHeader", () => ({ BlogHeader: () => null }));
vi.mock("@/components/NewsletterSignup", () => ({ NewsletterSignup: () => null }));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPrimaryBlogSlug: vi.fn(async () => "notturni"),
  getPublicBlog: vi.fn(),
  getPageLayout: vi.fn(async () => null),
  getPublicBlogPosts: vi.fn(async () => []),
  getPublicBlogCategories: vi.fn(async () => []),
  getPublicBlogConfig: vi.fn(async () => ({})),
  getPublicPublications: vi.fn(async () => []),
  getPublicOutline: vi.fn(async () => []),
}));

import { BlogHome } from "@/components/blog/BlogHome";
import { getPublicBlog } from "@/lib/server-api";

const COVER = "https://example.com/cover.png";

const render = async (cover: Record<string, unknown>) => {
  vi.mocked(getPublicBlog).mockResolvedValue({
    slug: "notturni",
    title: "Diario",
    kind: "blog",
    display_mode: "feed",
    default_locale: "it",
    cover_image_url: COVER,
    cover_image_is_sensitive: false,
    ...cover,
  } as never);
  return renderToStaticMarkup(await BlogHome({ blogSlug: "notturni" }));
};

beforeEach(() => {
  vi.stubEnv("NOCT_SITE_URL", "https://example.com");
  vi.stubEnv("NOCT_DEPLOYMENT_MODE", "solo");
  vi.stubEnv("NOCT_SUBDOMAINS_ENABLED", "false");
});

afterEach(() => {
  vi.unstubAllEnvs();
});

describe("BlogHome cover format and focus", () => {
  it("applies the stored format as a phone ratio and an sm-and-up ratio", async () => {
    const html = await render({ cover_image_format: "tall" });
    expect(html).toContain("aspect-square sm:aspect-[16/9]");
    expect(html).not.toContain("aspect-[21/6]");
  });

  it("applies the vertical focus as object-position", async () => {
    const html = await render({ cover_image_format: "standard", cover_image_focus_y: 30 });
    expect(html).toContain("object-position:50% 30%");
  });

  it("defaults to panoramic and centre focus when the fields are absent", async () => {
    const html = await render({});
    expect(html).toContain("aspect-[16/9] sm:aspect-[21/6]");
    expect(html).toContain("object-position:50% 50%");
  });

  it("uses the sensitive wrapper only for a sensitive cover, and keeps the frame and focus on it", async () => {
    const html = await render({ cover_image_format: "standard", cover_image_focus_y: 80, cover_image_is_sensitive: true });
    expect(html).toContain("sensitive-image-wrapper");
    expect(html).toContain("aspect-[4/3] sm:aspect-[21/9]");
    expect(html).toContain("object-position:50% 80%");
  });

  it("never adds the sensitive wrapper class to a non-sensitive cover", async () => {
    const html = await render({ cover_image_format: "tall", cover_image_is_sensitive: false });
    expect(html).not.toContain("sensitive-image-wrapper");
  });
});
