import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import GraphPage from "@/app/dashboard/mappa/page";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({ solo: false, role: "super_admin" as string }));

vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteFlags: () => ({ isSolo: h.solo, subdomainsEnabled: false }) }));
vi.mock("@/components/graph/KnowledgeGraph", () => ({ KnowledgeGraph: () => null, NODE_COLOR: {} }));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => null }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { platform_role: h.role, username: "foo" },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));
const graphGet = vi.hoisted(() => vi.fn());
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: { graph: { get: graphGet } },
}));

beforeEach(() => {
  h.solo = false;
  h.role = "super_admin";
  graphGet.mockReset().mockResolvedValue({ nodes: [], edges: [], truncated: false });
});

/** Renders the page and waits for the first graph request to settle. */
async function renderPage() {
  renderWithIntl(<GraphPage />);
  await waitFor(() => expect(graphGet).toHaveBeenCalled());
}

describe("map toggles", () => {
  it("platform, admin: shows the three toggles", async () => {
    await renderPage();
    expect(screen.getAllByRole("switch")).toHaveLength(3);
    expect(screen.getByText("Whole platform (public content only)")).toBeInTheDocument();
  });

  it("solo, admin: hides the whole-platform toggle", async () => {
    h.solo = true;
    await renderPage();
    expect(screen.getAllByRole("switch")).toHaveLength(2);
    expect(screen.queryByText("Whole platform (public content only)")).toBeNull();
  });

  it("platform, non-admin: hides the whole-platform toggle", async () => {
    h.role = "user";
    await renderPage();
    expect(screen.getAllByRole("switch")).toHaveLength(2);
    expect(screen.queryByText("Whole platform (public content only)")).toBeNull();
  });
});

describe("map legend", () => {
  it("lists the image tag edge kind", async () => {
    await renderPage();
    // legend is shown with the graph; an image_tag edge must not break the render
    graphGet.mockResolvedValue({
      nodes: [
        { id: "blog:b", type: "blog", label: "B", slug: "b", kind: "blog" },
        { id: "post:1", type: "post", label: "P", blog: "b", slug: "p", locale: "it", status: "published", published_at: "2026-01-01T00:00:00Z", path: "/b/p" },
        { id: "tag:foo", type: "tag", label: "#foo", tag: "foo" },
      ],
      edges: [
        { source: "post:1", target: "blog:b", type: "in" },
        { source: "post:1", target: "tag:foo", type: "image_tag" },
      ],
      truncated: false,
    });
    renderWithIntl(<GraphPage />);
    expect(await screen.findByText("Image tag")).toBeInTheDocument();
  });
});
