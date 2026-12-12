import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
}));
vi.mock("@/lib/server-api", () => ({ getActiveModules: vi.fn(async () => null) }));
vi.mock("@/components/SearchTrigger", () => ({ SearchTrigger: () => null }));
vi.mock("@/components/shell/PlatformMark", () => ({ PlatformMark: () => null }));

import { BlogHeader } from "@/components/shell/BlogHeader";

const render = async (flags: { hasBibliography?: boolean; hasMedia?: boolean; hasLinks?: boolean }) =>
  renderToStaticMarkup(await BlogHeader({ blogSlug: "diario", basePath: "/diario", name: "Diario", current: "posts", ...flags }));

describe("BlogHeader section entries", () => {
  it("shows bibliography, media and links by default", async () => {
    const html = await render({});
    expect(html).toContain('href="/diario/bibliografia"');
    expect(html).toContain('href="/diario/media"');
    expect(html).toContain('href="/diario/link"');
  });

  it("hides each section entry when its flag is false, leaving the others", async () => {
    const html = await render({ hasBibliography: false, hasMedia: true, hasLinks: false });
    expect(html).not.toContain("/diario/bibliografia");
    expect(html).not.toContain("/diario/link");
    expect(html).toContain('href="/diario/media"');
  });
});
