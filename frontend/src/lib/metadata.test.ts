import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("server-only", () => ({}));
vi.mock("next-intl/server", () => ({ getLocale: vi.fn(async () => "it") }));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null), getSiteSeo: vi.fn(async () => null) }));

import { getSiteSeo } from "@/lib/server-api";
import { spaceIcons, spaceTitle, spaceTitleOf } from "@/lib/metadata";

const PLATFORM = { platformName: "bluinks.eu", solo: false };
const SOLO = { platformName: "bluinks.eu", solo: true };

describe("spaceTitle", () => {
  it("platform home: Title · Subtitle | Powered by <platform>", () => {
    expect(spaceTitle({ title: "Titolo", subtitle: "Sottotitolo" }, PLATFORM)).toBe("Titolo · Sottotitolo | Powered by bluinks.eu");
  });

  it("platform subpage: Page · Title · Subtitle | Powered by <platform>", () => {
    expect(spaceTitle({ page: "Media", title: "Titolo", subtitle: "Sottotitolo" }, PLATFORM)).toBe(
      "Media · Titolo · Sottotitolo | Powered by bluinks.eu",
    );
  });

  it("solo: no platform suffix", () => {
    expect(spaceTitle({ page: "Media", title: "Titolo", subtitle: "Sottotitolo" }, SOLO)).toBe("Media · Titolo · Sottotitolo");
    expect(spaceTitle({ title: "Titolo", subtitle: "Sottotitolo" }, SOLO)).toBe("Titolo · Sottotitolo");
  });

  it("omits a missing or blank subtitle with its separator", () => {
    expect(spaceTitle({ title: "Titolo", subtitle: null }, SOLO)).toBe("Titolo");
    expect(spaceTitle({ page: "Media", title: "Titolo", subtitle: "   " }, PLATFORM)).toBe("Media · Titolo | Powered by bluinks.eu");
  });

  it("omits a missing page name", () => {
    expect(spaceTitle({ page: "", title: "Titolo", subtitle: "Sottotitolo" }, SOLO)).toBe("Titolo · Sottotitolo");
  });

  it("without parts it is the platform name alone", () => {
    expect(spaceTitle({}, PLATFORM)).toBe("bluinks.eu");
    expect(spaceTitle({}, SOLO)).toBe("bluinks.eu");
  });
});

describe("spaceTitleOf", () => {
  beforeEach(() => {
    vi.stubEnv("NOCT_SITE_URL", "https://example.com");
    vi.stubEnv("NOCT_SITE_NAME", "Notturni");
  });

  afterEach(() => {
    vi.unstubAllEnvs();
    vi.mocked(getSiteSeo).mockResolvedValue(null);
  });

  it("platform: absolute title with the env platform name", async () => {
    vi.stubEnv("NOCT_DEPLOYMENT_MODE", "platform");
    expect(await spaceTitleOf({ title: "Titolo", subtitle: "Sottotitolo" })).toEqual({
      absolute: "Titolo · Sottotitolo | Powered by Notturni",
    });
  });

  it("platform: the platform name from /admin/seo wins", async () => {
    vi.stubEnv("NOCT_DEPLOYMENT_MODE", "platform");
    vi.mocked(getSiteSeo).mockResolvedValue({ site_name: "bluinks.eu" } as never);
    expect(await spaceTitleOf({ page: "Media", title: "Titolo" })).toEqual({ absolute: "Media · Titolo | Powered by bluinks.eu" });
  });

  it("solo: absolute title without suffix", async () => {
    vi.stubEnv("NOCT_DEPLOYMENT_MODE", "solo");
    expect(await spaceTitleOf({ page: "Media", title: "Titolo", subtitle: "Sottotitolo" })).toEqual({
      absolute: "Media · Titolo · Sottotitolo",
    });
  });
});

describe("spaceIcons", () => {
  it("uses the space favicon when set", () => {
    expect(spaceIcons("https://example.com/fav.png")).toEqual({ icon: "https://example.com/fav.png" });
  });

  it("sets no icon link when the space has no favicon", () => {
    expect(spaceIcons(null)).toEqual({ icon: [] });
    expect(spaceIcons(undefined)).toEqual({ icon: [] });
  });
});
