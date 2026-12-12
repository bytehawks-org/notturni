import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
}));
const modules = vi.hoisted(() => ({ list: null as string[] | null }));
vi.mock("@/lib/server-api", () => ({ getActiveModules: vi.fn(async () => modules.list) }));
vi.mock("@/components/SearchTrigger", () => ({ SearchTrigger: () => null }));
vi.mock("@/components/shell/PlatformMark", () => ({ PlatformMark: () => null }));

import { BlogHeader } from "@/components/shell/BlogHeader";

const render = async (hasMap?: boolean) =>
  renderToStaticMarkup(await BlogHeader({ blogSlug: "diario", basePath: "/diario", name: "Diario", current: "posts", hasMap }));

describe("BlogHeader map entry", () => {
  it("shows the Mappa link only when the map is enabled", async () => {
    const on = await render(true);
    expect(on).toContain('href="/diario/mappa"');
    expect(on).toContain(">map<");
  });

  it("hides the Mappa link when the map is disabled or not passed", async () => {
    expect(await render(false)).not.toContain("/mappa");
    expect(await render()).not.toContain("/mappa");
  });
});

describe("BlogHeader with optional modules off", () => {
  it("hides the entries of the modules that are off, even when the Space enables them", async () => {
    modules.list = ["wiki"];
    const html = renderToStaticMarkup(
      await BlogHeader({ blogSlug: "diario", basePath: "/diario", name: "Diario", current: "posts", hasMap: true, hasPublications: true, hasWiki: true }),
    );
    modules.list = null;
    expect(html).not.toContain("/diario/mappa");
    expect(html).not.toContain("/diario/pub");
    expect(html).not.toContain("/diario/bibliografia");
    expect(html).toContain("/diario/wiki");
    expect(html).toContain("/diario/link");
  });
});
