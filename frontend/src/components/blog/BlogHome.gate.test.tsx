import { describe, expect, it, vi } from "vitest";

import { AccessGate } from "@/components/blog/AccessGate";
import { BlogHome, blogHomeMetadata } from "@/components/blog/BlogHome";
import { AccessRequiredError } from "@/lib/access-required";

vi.mock("server-only", () => ({}));
vi.mock("next/navigation", () => ({
  notFound: () => {
    throw new Error("NEXT_NOT_FOUND");
  },
}));
vi.mock("next-intl/server", () => ({ getTranslations: () => Promise.resolve((key: string) => key) }));
vi.mock("@/lib/blog-links", () => ({
  currentBlogLinks: () => Promise.resolve({ basePath: "/circolo", homeHref: "/circolo", fromPermalink: (p: string) => p }),
}));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPrimaryBlogSlug: () => Promise.resolve(null),
  getPublicBlog: () => Promise.reject(new AccessRequiredError("login")),
  getSpaceLayout: vi.fn(async () => null),
  getPublicBlogPosts: () => Promise.reject(new AccessRequiredError("login")),
  getPublicBlogCategories: () => Promise.resolve([]),
  getPublicBlogConfig: () => Promise.resolve(null),
  getPublicOutline: () => Promise.resolve([]),
  getPublicPublications: () => Promise.resolve([]),
}));

describe("BlogHome for a members blog and an anonymous caller", () => {
  it("renders only the client gate: no content, no 404", async () => {
    const element = await BlogHome({ blogSlug: "circolo" });

    expect(element.type).toBe(AccessGate);
    expect(element.props).toEqual({ kind: "blog", blogSlug: "circolo", basePath: "/circolo" });
  });

  it("asks crawlers not to index the page", async () => {
    const metadata = await blogHomeMetadata({ blogSlug: "circolo" }, Promise.resolve({}) as never);

    expect(metadata).toEqual({ robots: { index: false, follow: false } });
  });
});
