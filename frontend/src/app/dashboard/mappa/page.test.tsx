import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import GraphPage from "@/app/dashboard/mappa/page";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({ solo: false, role: "super_admin" as string }));

vi.mock("@/components/SiteConfigProvider", () => ({ useSiteFlags: () => ({ isSolo: h.solo, subdomainsEnabled: false }) }));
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
