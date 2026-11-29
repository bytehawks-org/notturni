import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

vi.mock("next-intl/server", () => ({
  getTranslations: () => Promise.resolve((key: string) => key),
}));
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
