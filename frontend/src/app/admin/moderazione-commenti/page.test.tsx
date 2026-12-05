import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import DashboardCommentModerationPage from "@/app/admin/moderazione-commenti/page";
import { renderWithIntl } from "@/test/render";

const api = vi.hoisted(() => ({ listComments: vi.fn(), dismissCommentReport: vi.fn(), approve: vi.fn(), reject: vi.fn() }));
vi.mock("@/lib/primary-blog-client", () => ({ usePrimaryBlogSlug: () => null }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { platform_role: "moderatore" },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));
vi.mock("@/lib/api", () => {
  class ApiClientError extends Error {
    status: number;
    constructor(status: number, message: string) {
      super(message);
      this.status = status;
    }
  }
  return { ApiClientError, api: {
    admin: { listComments: api.listComments, dismissCommentReport: api.dismissCommentReport },
    comments: { approve: api.approve, reject: api.reject },
  } };
});

// Synthetic data only.
const reported = (id: string, content: string) => ({
  id,
  blog_slug: "foo",
  post_slug: "post-1",
  post_title: "Post",
  author_display_name: "Anna",
  content,
  status: "approved",
  created_at: "2026-01-01T00:00:00Z",
  reported_to_platform: true,
  report_note: "spam",
  reported_at: "2026-01-02T00:00:00Z",
});

describe("admin comments queue: dismiss report", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.listComments.mockResolvedValue([reported("c1", "first comment"), reported("c2", "second comment")]);
  });

  it("dismissing a report calls the endpoint and removes the item from the list", async () => {
    api.dismissCommentReport.mockResolvedValue({ id: "c1", reported_to_platform: false });
    renderWithIntl(<DashboardCommentModerationPage />);
    await screen.findByText("first comment");

    const buttons = screen.getAllByRole("button", { name: "Dismiss report" });
    expect(buttons).toHaveLength(2);
    fireEvent.click(buttons[0]);

    await waitFor(() => expect(screen.queryByText("first comment")).not.toBeInTheDocument());
    expect(api.dismissCommentReport).toHaveBeenCalledWith("tok", "c1");
    expect(screen.getByText("second comment")).toBeInTheDocument();
  });

  it("keeps the item and shows the error when the dismiss call fails", async () => {
    const { ApiClientError } = await import("@/lib/api");
    api.dismissCommentReport.mockRejectedValue(new ApiClientError(404, "Comment not found."));
    renderWithIntl(<DashboardCommentModerationPage />);
    await screen.findByText("first comment");
    fireEvent.click(screen.getAllByRole("button", { name: "Dismiss report" })[0]);
    expect(await screen.findByText("Comment not found.")).toBeInTheDocument();
    expect(screen.getByText("first comment")).toBeInTheDocument();
  });
});
