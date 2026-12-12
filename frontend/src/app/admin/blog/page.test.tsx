import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import AdminBlogsPage from "@/app/admin/blog/page";
import { renderWithIntl } from "@/test/render";

const flags = vi.hoisted(() => ({ isSolo: false, subdomainsEnabled: true }));
vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteFlags: () => flags }));
const toast = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/Toast", () => ({ useToast: () => toast }));
vi.mock("next/navigation", () => ({ useSearchParams: () => new URLSearchParams() }));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => null }));
vi.mock("@/lib/experimental", () => ({ useExperimentalFeatures: () => [] }));
const auth = vi.hoisted(() => ({ authFetch: (fn: (token: string) => unknown) => Promise.resolve().then(() => fn("tok")) }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => auth }));

const api = vi.hoisted(() => ({ listBlogsFiltered: vi.fn(), createBlog: vi.fn() }));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: { admin: api },
}));

beforeEach(() => {
  flags.isSolo = false;
  toast.mockReset();
  api.listBlogsFiltered.mockReset().mockResolvedValue([]);
  api.createBlog.mockReset().mockResolvedValue({ slug: "ab", owner_username: "anna" });
});

function fill() {
  fireEvent.change(screen.getByLabelText("Address (slug)"), { target: { value: " ab " } });
  fireEvent.change(screen.getByLabelText("Space title"), { target: { value: "Titolo" } });
  fireEvent.change(screen.getByLabelText("Owner (email or username)"), { target: { value: "anna@example.com" } });
  fireEvent.click(screen.getByRole("button", { name: "Create space" }));
}

describe("admin space creation", () => {
  it("creates the space for the owner and reloads the list", async () => {
    renderWithIntl(<AdminBlogsPage />);
    await waitFor(() => expect(api.listBlogsFiltered).toHaveBeenCalledTimes(1));
    fill();
    await waitFor(() => expect(api.listBlogsFiltered).toHaveBeenCalledTimes(2));
    expect(api.createBlog).toHaveBeenCalledWith("tok", {
      slug: "ab",
      title: "Titolo",
      owner: "anna@example.com",
      kind: "blog",
      visibility: "public",
    });
    expect(toast).toHaveBeenCalledWith("Space “ab” assigned to @anna.");
    expect(screen.getByLabelText("Address (slug)")).toHaveValue("");
  });

  it("shows the server refusal and keeps the input", async () => {
    const { ApiClientError } = await import("@/lib/api");
    api.createBlog.mockRejectedValue(new (ApiClientError as unknown as new (m: string) => Error)("Slug già in uso."));
    renderWithIntl(<AdminBlogsPage />);
    fill();
    expect(await screen.findByText("Slug già in uso.")).toBeInTheDocument();
    expect(screen.getByLabelText("Address (slug)")).toHaveValue(" ab ");
  });

  it("is hidden in solo mode", async () => {
    flags.isSolo = true;
    renderWithIntl(<AdminBlogsPage />);
    await waitFor(() => expect(api.listBlogsFiltered).toHaveBeenCalled());
    expect(screen.queryByRole("button", { name: "Create space" })).not.toBeInTheDocument();
  });
});
