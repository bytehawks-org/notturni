import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { PasswordGate } from "@/components/blog/PasswordGate";

const auth = vi.hoisted(() => ({
  value: { user: null as unknown, loading: false, authFetch: vi.fn() },
}));
const api = vi.hoisted(() => ({ posts: { unlock: vi.fn() } }));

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
vi.mock("next-intl", () => ({ useTranslations: () => (key: string) => key }));

const fetchMock = vi.fn<typeof fetch>();
const props = { postId: "p1", blogSlug: "diario", postSlug: "segreto" };
const opened = { id: "p1", title: "Segreto", subtitle: "Sotto", author_display_name: "Anna", published_at: null, html: "<p>Testo aperto</p>" };

beforeEach(() => {
  vi.stubGlobal("fetch", fetchMock);
  window.sessionStorage.clear();
  auth.value = { user: null, loading: false, authFetch: vi.fn(async (fn: (t: string) => unknown) => fn("tok")) };
});
afterEach(() => {
  cleanup();
  fetchMock.mockReset();
  api.posts.unlock.mockReset();
  vi.unstubAllGlobals();
});

describe("PasswordGate", () => {
  it("shows the form to an anonymous reader without a token, loading nothing", async () => {
    render(<PasswordGate {...props} />);

    expect(await screen.findByText("notice")).toBeTruthy();
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("unlocks with the password, stores the token for the tab and shows the body", async () => {
    api.posts.unlock.mockResolvedValue({ token: "t-1", expires_at: "x", header: "x-noct-post-unlock" });
    fetchMock.mockResolvedValue(Response.json(opened));
    render(<PasswordGate {...props} />);

    fireEvent.change(await screen.findByLabelText("label"), { target: { value: "apriti" } });
    fireEvent.click(screen.getByRole("button", { name: "submit" }));

    expect(await screen.findByText("Testo aperto")).toBeTruthy();
    expect(screen.getByText("Sotto")).toBeTruthy();
    expect(api.posts.unlock).toHaveBeenCalledWith("p1", "apriti");
    const [, init] = fetchMock.mock.calls[0];
    expect(new Headers(init?.headers).get("x-noct-post-unlock")).toBe("t-1");
    expect(window.sessionStorage.getItem("noct:unlock:p1")).toBe("t-1");
  });

  it("says when the password is wrong", async () => {
    const { ApiClientError } = await import("@/lib/api");
    api.posts.unlock.mockRejectedValue(new ApiClientError(403, "no"));
    render(<PasswordGate {...props} />);

    fireEvent.change(await screen.findByLabelText("label"), { target: { value: "sbagliata" } });
    fireEvent.click(screen.getByRole("button", { name: "submit" }));

    expect((await screen.findByRole("alert")).textContent).toBe("wrong");
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("opens at once with a stored token, and forgets it when it no longer opens the post", async () => {
    window.sessionStorage.setItem("noct:unlock:p1", "t-old");
    fetchMock.mockResolvedValueOnce(new Response(null, { status: 403 }));
    render(<PasswordGate {...props} />);

    expect(await screen.findByText("notice")).toBeTruthy();
    expect(window.sessionStorage.getItem("noct:unlock:p1")).toBeNull();
  });

  it("opens the post for a member of the Space through the session", async () => {
    auth.value.user = { id: "u1" };
    fetchMock.mockResolvedValue(Response.json(opened));
    render(<PasswordGate {...props} />);

    expect(await screen.findByText("Testo aperto")).toBeTruthy();
    const [, init] = fetchMock.mock.calls[0];
    expect(new Headers(init?.headers).get("authorization")).toBe("Bearer tok");
    await waitFor(() => expect(screen.queryByText("notice")).toBeNull());
  });
});
