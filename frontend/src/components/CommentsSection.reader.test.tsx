import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { CommentsSection } from "@/components/CommentsSection";
import { renderWithIntl } from "@/test/render";

const m = vi.hoisted(() => ({
  user: null as null | { id?: string; is_reader?: boolean },
  report: vi.fn(),
  list: [] as unknown[],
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
    comments: { listApproved: async () => m.list, create: m.create, report: m.report },
  },
}));

describe("CommentsSection reader links", () => {
  beforeEach(() => {
    m.user = null;
    m.signup = true;
    m.create.mockReset();
    m.report.mockReset();
    m.list = [];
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

  it("a reader can report the comment of someone else, not their own", async () => {
    m.user = { id: "u-reader", is_reader: true };
    m.list = [
      { id: "c1", post_id: "p1", parent_id: null, author_id: "u-other", author_display_name: "Anna", author_avatar_url: null, status: "approved", content: "ciao", created_at: "2026-01-01T00:00:00Z" },
      { id: "c2", post_id: "p1", parent_id: null, author_id: "u-reader", author_display_name: "Rita", author_avatar_url: null, status: "approved", content: "mio", created_at: "2026-01-01T00:00:00Z" },
    ];
    m.report.mockResolvedValue({ id: "c1" });
    const { fireEvent } = await import("@testing-library/react");
    renderWithIntl(<CommentsSection postId="p1" mode="members" />);
    const buttons = await screen.findAllByRole("button", { name: "Report" });
    expect(buttons).toHaveLength(1);
    fireEvent.click(buttons[0]);
    fireEvent.change(screen.getByPlaceholderText("Why do you report this comment?"), { target: { value: "spam" } });
    fireEvent.click(screen.getByRole("button", { name: "Send report" }));
    expect(await screen.findByText(/Report sent/)).toBeInTheDocument();
    expect(m.report).toHaveBeenCalledWith("tok", "c1", "spam");
  });

  it("signed out: no report button", async () => {
    m.list = [{ id: "c1", post_id: "p1", parent_id: null, author_id: "u-other", author_display_name: "Anna", author_avatar_url: null, status: "approved", content: "ciao", created_at: "2026-01-01T00:00:00Z" }];
    renderWithIntl(<CommentsSection postId="p1" mode="members" />);
    await screen.findByText("ciao");
    expect(screen.queryByRole("button", { name: "Report" })).not.toBeInTheDocument();
  });
});

describe("CommentsSection reply and anonymous posting", () => {
  beforeEach(() => {
    m.user = null;
    m.signup = true;
    m.create.mockReset();
    m.list = [
      { id: "c1", post_id: "p1", parent_id: null, author_id: "u-other", author_display_name: "Anna", author_avatar_url: null, status: "approved", content: "ciao", created_at: "2026-01-01T00:00:00Z" },
    ];
  });

  it("members mode, signed out: no Reply button on the comments", async () => {
    renderWithIntl(<CommentsSection postId="p1" mode="members" />);
    await screen.findByText("ciao");
    expect(screen.queryByRole("button", { name: "Reply" })).not.toBeInTheDocument();
  });

  it("everyone mode, signed out: Reply button is shown", async () => {
    renderWithIntl(<CommentsSection postId="p1" mode="everyone" />);
    await screen.findByText("ciao");
    expect(screen.getByRole("button", { name: "Reply" })).toBeInTheDocument();
  });

  it("everyone mode, anonymous post: shows the pending notice", async () => {
    m.create.mockResolvedValue({ id: "c2", status: "pending" });
    const { fireEvent } = await import("@testing-library/react");
    renderWithIntl(<CommentsSection postId="p1" mode="everyone" />);
    fireEvent.change(await screen.findByLabelText("Name"), { target: { value: "Guest" } });
    fireEvent.change(screen.getByLabelText("Email (not published)"), { target: { value: "guest@example.com" } });
    fireEvent.change(screen.getByPlaceholderText("Write a comment…"), { target: { value: "hi" } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(await screen.findByText(/visible after moderation/)).toBeInTheDocument();
  });
});
