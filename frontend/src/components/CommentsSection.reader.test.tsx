import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { CommentsSection } from "@/components/CommentsSection";
import { renderWithIntl } from "@/test/render";

const m = vi.hoisted(() => ({
  user: null as null | { is_reader?: boolean },
  signup: true,
  create: vi.fn(),
}));
vi.mock("next/script", () => ({ default: () => null }));
vi.mock("@/lib/nonce-context", () => ({ useNonce: () => null }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => ({ user: m.user, accessToken: "tok" }) }));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: {
    config: { get: async () => ({ turnstile_site_key: null, reader_signup_enabled: m.signup }) },
    comments: { listApproved: async () => [], create: m.create },
  },
}));

describe("CommentsSection reader links", () => {
  beforeEach(() => {
    m.user = null;
    m.signup = true;
    m.create.mockReset();
  });

  it("members mode, signed out, sign-up on: links to sign in and sign up", async () => {
    renderWithIntl(<CommentsSection postId="p1" mode="members" />);
    expect(await screen.findByRole("link", { name: "Sign up" })).toHaveAttribute("href", "/register");
    expect(screen.getByRole("link", { name: "Sign in" })).toHaveAttribute("href", "/login");
  });

  it("members mode, sign-up off: no sign-up link", async () => {
    m.signup = false;
    renderWithIntl(<CommentsSection postId="p1" mode="members" />);
    await screen.findByRole("link", { name: "Sign in" });
    await waitFor(() => expect(screen.queryByRole("link", { name: "Sign up" })).not.toBeInTheDocument());
  });

  it("reader posting: tells the comment waits for moderation", async () => {
    m.user = { is_reader: true };
    m.create.mockResolvedValue({ id: "c1", status: "pending" });
    const { fireEvent } = await import("@testing-library/react");
    renderWithIntl(<CommentsSection postId="p1" mode="members" />);
    fireEvent.change(await screen.findByPlaceholderText("Write a comment…"), { target: { value: "hi" } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(await screen.findByText(/visible after moderation/)).toBeInTheDocument();
  });
});
