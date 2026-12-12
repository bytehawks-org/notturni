import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { FollowBlogButton } from "@/components/blog/FollowBlogButton";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({ solo: false }));

vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteFlags: () => ({ isSolo: h.solo, subdomainsEnabled: false }) }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { platform_role: "user", username: "foo" },
    loading: false,
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));
const blogs = vi.hoisted(() => ({
  followers: vi.fn(),
  followStatus: vi.fn(),
  follow: vi.fn(),
  unfollow: vi.fn(),
}));
const followers = blogs.followers;
vi.mock("@/lib/api", () => ({ api: { blogs } }));

beforeEach(() => {
  h.solo = false;
  // Synthetic followers: "foo" (the signed-in user) and one other account.
  followers.mockReset().mockResolvedValue([{ username: "foo" }, { username: "bar" }]);
  blogs.followStatus.mockReset().mockResolvedValue({ following: true });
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

describe("FollowBlogButton state", () => {
  it("shows Following when the viewer is hidden from the public list but follows the blog", async () => {
    // Synthetic: the public follower list does not contain "foo" (reader or unlisted account);
    // the viewer's own status says it follows.
    followers.mockResolvedValue([{ username: "bar" }]);
    blogs.followStatus.mockResolvedValue({ following: true });
    renderWithIntl(<FollowBlogButton slug="synthetic-blog" />);

    expect(await screen.findByRole("button", { name: "Following · 1" })).toBeEnabled();
    expect(blogs.followStatus).toHaveBeenCalledWith("tok", "synthetic-blog");
  });

  it("shows Follow and stays disabled until the status is known", async () => {
    let resolve: (v: { following: boolean }) => void = () => {};
    blogs.followStatus.mockReturnValue(new Promise((r) => (resolve = r)));
    renderWithIntl(<FollowBlogButton slug="synthetic-blog" />);

    expect(await screen.findByRole("button", { name: /Follow/ })).toBeDisabled();
    resolve({ following: false });
    await waitFor(() => expect(screen.getByRole("button", { name: /Follow/ })).toBeEnabled());
  });
});
