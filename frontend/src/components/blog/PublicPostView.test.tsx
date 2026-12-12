import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { PostSubtitle, PublicPostView } from "@/components/blog/PublicPostView";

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
  blogLinks: () => Promise.resolve({ basePath: "", fromPermalink: (p: string) => p }),
}));
vi.mock("@/lib/server-api", () => ({ isModuleActive: vi.fn(async () => true), getActiveModules: vi.fn(async () => null),
  getPrimaryBlogSlug: () => Promise.resolve("mia-pagina"),
  getPublicPostByPermalink: () => Promise.resolve(null),
  getPublicBlog: () => Promise.resolve(null),
  getPublicBlogConfig: () => Promise.resolve({}),
  getPublicPostTranslations: () => Promise.resolve([]),
  getPublicPublication: () => Promise.resolve(null),
  getPublicPublications: () => Promise.resolve([]),
  getPublicBacklinks: () => Promise.resolve([]),
  getPublicOutline: () => Promise.resolve([]),
}));

describe("PublicPostView", () => {
  it("unknown post: returns notFound", async () => {
    await expect(
      PublicPostView({ params: Promise.resolve({ blogSlug: "mia-pagina", postSlug: "non-esiste" }) })
    ).rejects.toThrow("NEXT_NOT_FOUND");
  });
});

describe("PostSubtitle", () => {
  afterEach(() => cleanup());

  it("renders the subtitle as an italic paragraph with the deck sizes", () => {
    render(<PostSubtitle text="Un sottotitolo" />);

    const el = screen.getByText("Un sottotitolo");
    expect(el.tagName).toBe("P");
    expect(el.className).toContain("italic");
    expect(el.className).toContain("font-serif");
    expect(el.className).toContain("text-[24px]");
    expect(el.className).toContain("md:text-[30px]");
    expect(el.classList).toContain("mt-2");
  });

  it("uses the negative top margin in the chapter header", () => {
    render(<PostSubtitle text="Capitolo" className="-mt-2" />);

    const el = screen.getByText("Capitolo");
    expect(el.classList).toContain("-mt-2");
    expect(el.classList).not.toContain("mt-2");
  });

  it.each([
    ["null", null],
    ["empty string", ""],
    ["undefined", undefined],
  ])("renders no element for %s", (_label, text) => {
    const { container } = render(<PostSubtitle text={text} />);

    expect(container.innerHTML).toBe("");
  });

  it("renders markup-like text as plain text, not as HTML", () => {
    const { container } = render(<PostSubtitle text="<b>x</b> *y*" />);

    expect(container.querySelector("b")).toBeNull();
    expect(screen.getByText("<b>x</b> *y*")).toBeTruthy();
  });
});
