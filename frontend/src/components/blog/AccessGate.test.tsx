import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AccessGate } from "@/components/blog/AccessGate";

const auth = vi.hoisted(() => ({
  value: { user: null as unknown, loading: false, authFetch: vi.fn() },
}));
const api = vi.hoisted(() => ({
  blogs: { get: vi.fn() },
  posts: { list: vi.fn() },
  wiki: { outline: vi.fn() },
  config: { get: vi.fn() },
}));

vi.mock("@/lib/auth-context", () => ({ useAuth: () => auth.value }));
vi.mock("@/lib/api", () => ({
  api,
  ApiClientError: class ApiClientError extends Error {
    status: number;
    constructor(status: number, message: string) {
      super(message);
      this.status = status;
    }
  },
}));
vi.mock("next/navigation", () => ({ usePathname: () => "/circolo/ciao" }));
vi.mock("next-intl", () => ({
  useLocale: () => "it",
  useTranslations: () => (key: string, values?: Record<string, string>) => (values ? `${key}:${values.name}` : key),
}));

const fetchMock = vi.fn<typeof fetch>();

beforeEach(() => {
  vi.stubGlobal("fetch", fetchMock);
  auth.value = { user: null, loading: false, authFetch: vi.fn(async (fn: (t: string) => unknown) => fn("tok")) };
  api.config.get.mockResolvedValue({ deployment_mode: "platform", registration_mode: "closed" });
});
afterEach(() => {
  cleanup();
  fetchMock.mockReset();
  api.blogs.get.mockReset();
  api.posts.list.mockReset();
  api.wiki.outline.mockReset();
  api.config.get.mockReset();
  vi.unstubAllGlobals();
});

const post = { kind: "post", blogSlug: "circolo", postSlug: "ciao", basePath: "/circolo" } as const;

describe("AccessGate", () => {
  it("renders nothing visible and loads nothing while the session is restored", () => {
    auth.value.loading = true;

    const { container } = render(<AccessGate {...post} />);

    expect(container.textContent).toBe("");
    expect(screen.queryByRole("link")).toBeNull();
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("shows a sign-in notice to an anonymous visitor and keeps the return path", () => {
    render(<AccessGate {...post} />);

    expect(screen.getByText("loginNotice")).toBeTruthy();
    expect(screen.getByRole("link", { name: "signIn" }).getAttribute("href")).toBe("/login?next=%2Fcircolo%2Fciao");
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("offers the sign-up only where the instance accepts new accounts", async () => {
    api.config.get.mockResolvedValue({ deployment_mode: "platform", registration_mode: "open" });
    render(<AccessGate {...post} />);
    await waitFor(() => expect(screen.getByRole("link", { name: "signUp" }).getAttribute("href")).toBe("/register"));
    expect(screen.getByText("signUpNotice")).toBeTruthy();
  });

  it("gives no sign-up link when registration is closed", async () => {
    render(<AccessGate {...post} />);
    await waitFor(() => expect(api.config.get).toHaveBeenCalled());
    expect(screen.queryByRole("link", { name: "signUp" })).toBeNull();
  });

  it("loads the wiki index of a members blog for a signed-in reader", async () => {
    auth.value.user = { id: "u1" };
    api.blogs.get.mockResolvedValue({ slug: "circolo", title: "Circolo", kind: "blog" });
    api.wiki.outline.mockResolvedValue([
      { id: "a", slug: "glossario", title: "Glossario", parent_id: null, depth: 0 },
      { id: "b", slug: "termine", title: "Termine", parent_id: "a", depth: 1 },
    ]);

    render(<AccessGate kind="wiki" blogSlug="circolo" basePath="/circolo" />);

    await waitFor(() => expect(screen.getByRole("link", { name: "Glossario" }).getAttribute("href")).toBe("/circolo/glossario"));
    expect(screen.getByRole("link", { name: "Termine" })).toBeTruthy();
    expect(api.config.get).not.toHaveBeenCalled();
  });

  it("loads a post for a signed-in reader through the route, with the token in the Authorization header", async () => {
    auth.value.user = { id: "u1" };
    fetchMock.mockResolvedValue(
      Response.json({ id: "p1", title: "Titolo riservato", author_display_name: "Ada", published_at: null, html: "<p>Corpo riservato</p>" }),
    );

    render(<AccessGate {...post} />);

    await waitFor(() => expect(screen.getByText("Titolo riservato")).toBeTruthy());
    expect(screen.getByText("Corpo riservato")).toBeTruthy();
    const [url, init] = fetchMock.mock.calls[0];
    expect(String(url)).toBe("/api/gated-post?blog=circolo&post=ciao");
    expect(new Headers((init as RequestInit).headers).get("authorization")).toBe("Bearer tok");
    expect((init as RequestInit).cache).toBe("no-store");
  });

  it("renders the subtitle under the title, and nothing when it is null", async () => {
    auth.value.user = { id: "u1" };
    fetchMock.mockResolvedValue(
      Response.json({ id: "p1", title: "Titolo", subtitle: "Un sottotitolo", author_display_name: "Ada", published_at: null, html: "" }),
    );

    const { unmount } = render(<AccessGate {...post} />);

    const subtitle = await screen.findByText("Un sottotitolo");
    expect(subtitle.tagName).toBe("P");
    expect(subtitle.className).toContain("italic");
    expect(subtitle.previousElementSibling?.tagName).toBe("H1");
    unmount();

    fetchMock.mockResolvedValue(
      Response.json({ id: "p1", title: "Titolo", subtitle: null, author_display_name: "Ada", published_at: null, html: "" }),
    );
    render(<AccessGate {...post} />);
    await waitFor(() => expect(screen.getByText("Titolo")).toBeTruthy());
    expect(screen.queryByText("Un sottotitolo")).toBeNull();
    expect(screen.getByText("Titolo").parentElement?.querySelectorAll("p.italic").length).toBe(0);
  });

  it("shows an error, not the notice, when a signed-in reader cannot load the post", async () => {
    auth.value.user = { id: "u1" };
    fetchMock.mockResolvedValue(Response.json({ code: "not_found" }, { status: 404 }));

    render(<AccessGate {...post} />);

    await waitFor(() => expect(screen.getByRole("alert").textContent).toBe("loadError"));
    expect(screen.queryByText("loginNotice")).toBeNull();
  });

  it("lists titles and links for a blog home", async () => {
    auth.value.user = { id: "u1" };
    api.blogs.get.mockResolvedValue({ title: "Il circolo" });
    api.posts.list.mockResolvedValue([{ id: "p1", slug: "ciao", title: "Ciao" }]);

    render(<AccessGate kind="blog" blogSlug="circolo" basePath="/circolo" />);

    await waitFor(() => expect(screen.getByText("Il circolo")).toBeTruthy());
    expect(screen.getByRole("link", { name: "Ciao" }).getAttribute("href")).toBe("/circolo/ciao");
    expect(api.posts.list).toHaveBeenCalledWith("tok", "circolo");
  });
});
