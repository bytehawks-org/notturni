import { describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next/navigation", () => ({
  notFound: vi.fn(() => {
    throw new Error("NEXT_NOT_FOUND");
  }),
}));
vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
  getLocale: () => Promise.resolve("it"),
}));
vi.mock("@/components/blog/BlogPageShell", () => ({ BlogPageShell: ({ children }: { children: React.ReactNode }) => <>{children}</> }));
vi.mock("@/components/blog/PostHeaderActions", () => ({ BlogHeaderActions: () => null }));
vi.mock("@/components/shell/BlogHeader", () => ({ BlogHeader: () => null }));
vi.mock("@/lib/blog-links", () => ({
  currentBlogLinks: vi.fn(async () => ({ basePath: "", homeHref: "/", fromPermalink: (p: string) => p })),
}));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPrimaryBlogSlug: vi.fn(async () => null),
  getPublicBlog: vi.fn(),
  getPublicBlogConfig: vi.fn(async () => ({})),
  getPublicPublications: vi.fn(async () => []),
  getBlogMediaBibliographyPage: vi.fn(async (_slug: string, q: object) => (await import("@/test/archive-server")).mediaPage([], q)),
}));

import MediaPage from "@/app/[blogSlug]/media/page";
import { getPublicBlog } from "@/lib/server-api";

// Synthetic blog data only.
const blogWith = (enabled: boolean) => ({
  title: "Diario",
  default_locale: "it",
  is_suspended: false,
  is_paused: false,
  public_media_enabled: enabled,
});

const load = () => MediaPage({ params: Promise.resolve({ blogSlug: "diario" }), searchParams: Promise.resolve({}) });

describe("media page section toggle", () => {
  it("calls notFound when the owner disabled the media section", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue(blogWith(false) as never);
    await expect(load()).rejects.toThrow("NEXT_NOT_FOUND");
  });

  it("does not call notFound when the media section is enabled", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue(blogWith(true) as never);
    await expect(load()).resolves.toBeTruthy();
  });
});
