import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({ getLocale: vi.fn(async () => "it") }));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null), getPublicBlog: vi.fn(), getSiteSeo: vi.fn(async () => null) }));
vi.mock("@/lib/metadata", async () => {
  const actual = await vi.importActual<typeof import("@/lib/metadata")>("@/lib/metadata");
  return { ...actual, withSiteOpenGraph: vi.fn(async (_p: unknown, og: object) => og) };
});

import { blogHomeMetadata } from "@/components/blog/BlogHome";
import { getPublicBlog } from "@/lib/server-api";

const parent = Promise.resolve({}) as never;
const blog = (over: Record<string, unknown> = {}) =>
  ({ title: "Diario", subtitle: "Note brevi", description: null, favicon_url: null, search_indexing_enabled: true, ...over }) as never;

beforeEach(() => {
  vi.stubEnv("NOCT_SITE_URL", "https://example.com");
  vi.stubEnv("NOCT_DEPLOYMENT_MODE", "solo");
});

afterEach(() => {
  vi.unstubAllEnvs();
  vi.clearAllMocks();
});

describe("blogHomeMetadata", () => {
  it("space home: absolute Title · Subtitle", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue(blog());
    const m = await blogHomeMetadata({ blogSlug: "diario" }, parent);
    expect(m.title).toEqual({ absolute: "Diario · Note brevi" });
  });

  it("platform space home: absolute title with the platform suffix", async () => {
    vi.stubEnv("NOCT_DEPLOYMENT_MODE", "platform");
    vi.stubEnv("NOCT_SITE_NAME", "bluinks.eu");
    vi.mocked(getPublicBlog).mockResolvedValue(blog());
    const m = await blogHomeMetadata({ blogSlug: "diario" }, parent);
    expect(m.title).toEqual({ absolute: "Diario · Note brevi | Powered by bluinks.eu" });
  });

  it("omits the subtitle when missing", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue(blog({ subtitle: null }));
    const m = await blogHomeMetadata({ blogSlug: "diario" }, parent);
    expect(m.title).toEqual({ absolute: "Diario" });
  });

  it("solo root home: the same absolute title", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue(blog());
    const m = await blogHomeMetadata({ blogSlug: "diario", root: true }, parent);
    expect(m.title).toEqual({ absolute: "Diario · Note brevi" });
  });

  it("sets the space favicon, or no icon link when unset", async () => {
    vi.mocked(getPublicBlog).mockResolvedValue(blog({ favicon_url: "https://example.com/f.png" }));
    expect((await blogHomeMetadata({ blogSlug: "diario", root: true }, parent)).icons).toEqual({ icon: "https://example.com/f.png" });
    vi.mocked(getPublicBlog).mockResolvedValue(blog());
    expect((await blogHomeMetadata({ blogSlug: "diario", root: true }, parent)).icons).toEqual({ icon: [] });
  });
});
