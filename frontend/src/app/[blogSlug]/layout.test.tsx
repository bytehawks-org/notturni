import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({ getLocale: vi.fn(async () => "it") }));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPublicBlog: vi.fn(),
  getSiteSeo: vi.fn(),
}));

import BlogLayout, { generateMetadata } from "@/app/[blogSlug]/layout";
import { getPublicBlog, getSiteSeo } from "@/lib/server-api";

const PLATFORM = { NOCT_SITE_URL: "https://example.com", NOCT_DEPLOYMENT_MODE: "platform", NOCT_SITE_NAME: "Notturni" };
const SOLO = { ...PLATFORM, NOCT_DEPLOYMENT_MODE: "solo" };

const blog = (over: Record<string, unknown> = {}) =>
  ({ title: "Diario", subtitle: "Note brevi", favicon_url: null, ...over }) as never;

const meta = () => generateMetadata({ params: Promise.resolve({ blogSlug: "diario" }) });

beforeEach(() => {
  vi.mocked(getSiteSeo).mockResolvedValue(null);
});

afterEach(() => {
  vi.unstubAllEnvs();
  vi.clearAllMocks();
});

describe("[blogSlug] layout metadata", () => {
  it("platform: absolute space title with the platform suffix", async () => {
    for (const [k, v] of Object.entries(PLATFORM)) vi.stubEnv(k, v);
    vi.mocked(getPublicBlog).mockResolvedValue(blog());
    const m = await meta();
    expect(m.title).toEqual({ absolute: "Diario · Note brevi | Powered by Notturni" });
  });

  it("solo: absolute space title without suffix", async () => {
    for (const [k, v] of Object.entries(SOLO)) vi.stubEnv(k, v);
    vi.mocked(getPublicBlog).mockResolvedValue(blog());
    expect((await meta()).title).toEqual({ absolute: "Diario · Note brevi" });
  });

  it("uses the platform name from /admin/seo", async () => {
    for (const [k, v] of Object.entries(PLATFORM)) vi.stubEnv(k, v);
    vi.mocked(getSiteSeo).mockResolvedValue({ site_name: "Portale" } as never);
    vi.mocked(getPublicBlog).mockResolvedValue(blog({ subtitle: null }));
    expect((await meta()).title).toEqual({ absolute: "Diario | Powered by Portale" });
  });

  it("has no template, so the pages' absolute titles are not wrapped again", async () => {
    for (const [k, v] of Object.entries(PLATFORM)) vi.stubEnv(k, v);
    vi.mocked(getPublicBlog).mockResolvedValue(blog());
    expect(Object.keys((await meta()).title as object)).toEqual(["absolute"]);
  });

  it("uses the space favicon when set", async () => {
    for (const [k, v] of Object.entries(PLATFORM)) vi.stubEnv(k, v);
    vi.mocked(getPublicBlog).mockResolvedValue(blog({ favicon_url: "https://example.com/m/fav.png" }));
    expect((await meta()).icons).toEqual({ icon: "https://example.com/m/fav.png" });
  });

  it("without a space favicon sets no icon link (not the portal icons)", async () => {
    for (const [k, v] of Object.entries(PLATFORM)) vi.stubEnv(k, v);
    vi.mocked(getSiteSeo).mockResolvedValue({ site_name: "Portale", icons: [{ url: "/x.png" }] } as never);
    vi.mocked(getPublicBlog).mockResolvedValue(blog());
    expect((await meta()).icons).toEqual({ icon: [] });
  });

  it("the layout renders its children unchanged", () => {
    const child = { type: "div" } as never;
    expect(BlogLayout({ children: child })).toBe(child);
  });
});
