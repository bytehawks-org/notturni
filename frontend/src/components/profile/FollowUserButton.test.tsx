import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { FollowUserButton } from "@/components/profile/FollowUserButton";
import { renderWithIntl } from "@/test/render";

vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { platform_role: "user", username: "viewer" },
    loading: false,
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));

const api = vi.hoisted(() => ({
  users: { following: vi.fn(), follow: vi.fn(), unfollow: vi.fn() },
}));
vi.mock("@/lib/api", () => ({ api }));

beforeEach(() => {
  api.users.following.mockReset();
  api.users.follow.mockReset();
  api.users.unfollow.mockReset();
});

describe("FollowUserButton state", () => {
  it("shows Unfollow when the viewer follows the profile, even if the viewer is hidden from the public list", async () => {
    // Synthetic: the public follower list of "target" does not contain "viewer" (hidden reader or
    // unlisted account); the viewer's own following list does.
    api.users.following.mockResolvedValue([{ username: "target" }]);
    renderWithIntl(<FollowUserButton username="target" />);

    expect(await screen.findByRole("button", { name: "Unfollow" })).toBeInTheDocument();
    expect(api.users.following).toHaveBeenCalledWith("viewer", "tok");
  });

  it("shows Follow when the viewer does not follow the profile", async () => {
    api.users.following.mockResolvedValue([{ username: "someone-else" }]);
    renderWithIntl(<FollowUserButton username="target" />);

    expect(await screen.findByRole("button", { name: "Follow" })).toBeEnabled();
  });

  it("keeps the button disabled until the state is known", async () => {
    let resolve: (v: { username: string }[]) => void = () => {};
    api.users.following.mockReturnValue(new Promise((r) => (resolve = r)));
    renderWithIntl(<FollowUserButton username="target" />);

    expect(screen.getByRole("button", { name: "Follow" })).toBeDisabled();
    resolve([]);
    await waitFor(() => expect(screen.getByRole("button", { name: "Follow" })).toBeEnabled());
  });
});
