import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { FollowBlogButton } from "@/components/blog/FollowBlogButton";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({ solo: false }));

vi.mock("@/components/SiteConfigProvider", () => ({ useSiteFlags: () => ({ isSolo: h.solo, subdomainsEnabled: false }) }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { platform_role: "user", username: "foo" },
    loading: false,
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));
const followers = vi.hoisted(() => vi.fn());
vi.mock("@/lib/api", () => ({
  api: { blogs: { followers, follow: vi.fn(), unfollow: vi.fn() } },
}));

beforeEach(() => {
  h.solo = false;
  // Synthetic followers: "foo" (the signed-in user) and one other account.
  followers.mockReset().mockResolvedValue([{ username: "foo" }, { username: "bar" }]);
});

describe("FollowBlogButton counter", () => {
  it("platform: shows the follower count next to the state", async () => {
    renderWithIntl(<FollowBlogButton slug="synthetic-blog" />);
    expect(await screen.findByRole("button", { name: "Following · 2" })).toBeInTheDocument();
    expect(followers).toHaveBeenCalledWith("synthetic-blog");
  });

  it("solo: shows the state without the counter, but still reads the followers", async () => {
    h.solo = true;
    renderWithIntl(<FollowBlogButton slug="synthetic-blog" />);
    await waitFor(() => expect(followers).toHaveBeenCalledWith("synthetic-blog"));
    expect(await screen.findByRole("button", { name: "Following" })).toBeInTheDocument();
    expect(screen.queryByText(/·/)).toBeNull();
  });
});
