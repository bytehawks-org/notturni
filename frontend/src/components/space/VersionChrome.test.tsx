import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { VersionBanner, VersionSelect } from "@/components/space/VersionChrome";

const versions = [
  { slug: "v2", label: "Versione 2", pages: 4, created_at: "2026-12-01T00:00:00Z", updated_at: "2026-12-01T00:00:00Z" },
  { slug: "v1", label: "Versione 1", pages: 3, created_at: "2026-06-01T00:00:00Z", updated_at: "2026-06-01T00:00:00Z" },
];
const labels = { title: "Versione", latest: "Corrente" };

describe("VersionSelect", () => {
  it("renders nothing without versions", () => {
    expect(renderToStaticMarkup(<VersionSelect versions={[]} current={null} currentHref="/" hrefFor={(v) => v} labels={labels} />)).toBe("");
  });

  it("lists the current pages and every version, showing the one on screen", () => {
    const html = renderToStaticMarkup(
      <VersionSelect versions={versions} current="v1" currentHref="/manuale" hrefFor={(v) => `/manuale/versioni/${v}`} labels={labels} />,
    );
    expect(html).toContain('href="/manuale"');
    expect(html).toContain('href="/manuale/versioni/v2"');
    // the summary shows the label of the version on screen
    expect(html).toMatch(/<summary[^]*Versione 1[^]*<\/summary>/);
  });

  it("shows the current pages when no version is selected", () => {
    const html = renderToStaticMarkup(<VersionSelect versions={versions} current={null} currentHref="/" hrefFor={(v) => v} labels={labels} />);
    expect(html).toMatch(/<summary[^]*Corrente[^]*<\/summary>/);
  });
});

describe("VersionBanner", () => {
  it("links to the current version", () => {
    const html = renderToStaticMarkup(<VersionBanner text="Versione 1, sola lettura." linkLabel="Vai alla corrente" href="/manuale" />);
    expect(html).toContain('role="note"');
    expect(html).toContain('href="/manuale"');
  });
});
