import { describe, expect, it, vi } from "vitest";

import { AccessGate } from "@/components/blog/AccessGate";
import { PublicPostView, generatePostMetadata } from "@/components/blog/PublicPostView";
import { AccessRequiredError } from "@/lib/access-required";

vi.mock("server-only", () => ({}));
vi.mock("next/navigation", () => ({
  notFound: () => {
    throw new Error("NEXT_NOT_FOUND");
  },
}));
vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
  getLocale: () => Promise.resolve("it"),
}));
vi.mock("@/lib/blog-path", () => ({
  blogLinks: () => Promise.resolve({ basePath: "/circolo", fromPermalink: (p: string) => p }),
}));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPrimaryBlogSlug: () => Promise.resolve(null),
  getPublicPostByPermalink: () => Promise.reject(new AccessRequiredError("login")),
  getPublicBlog: () => Promise.reject(new AccessRequiredError("login")),
  getPublicBlogConfig: () => Promise.resolve(null),
}));

describe("PublicPostView for a members blog and an anonymous caller", () => {
  it("renders only the client gate: no content, no 404", async () => {
    const element = await PublicPostView({ params: Promise.resolve({ blogSlug: "circolo", postSlug: "ciao" }) });

    expect(element.type).toBe(AccessGate);
    expect(element.props).toEqual({ kind: "post", blogSlug: "circolo", postSlug: "ciao", basePath: "/circolo" });
  });

  it("asks crawlers not to index the page", async () => {
    const metadata = await generatePostMetadata(
      { params: Promise.resolve({ blogSlug: "circolo", postSlug: "ciao" }) },
      Promise.resolve({}) as never,
    );

    expect(metadata).toEqual({ robots: { index: false, follow: false } });
  });
});
