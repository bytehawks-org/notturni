import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import MyMediaPage from "@/app/dashboard/media/page";
import type { Blog, MyMediaFile } from "@/lib/types";
import { ToastProvider } from "@/components/ui/Toast";
import { renderWithIntl } from "@/test/render";

const h = vi.hoisted(() => ({ userId: "user-foo" }));
const apiMock = vi.hoisted(() => ({
  myMedia: vi.fn(),
  memberOf: vi.fn(),
  listMine: vi.fn(),
}));

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { id: h.userId, platform_role: "user", username: "foo" },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: {
    users: { myMedia: apiMock.myMedia },
    blogs: { memberOf: apiMock.memberOf, listMine: apiMock.listMine },
  },
}));

/** Synthetic media file that belongs to the owned blog. */
const media = {
  id: "media-1",
  url: "https://cdn.example.com/a.jpg",
  content_type: "image/jpeg",
  size_bytes: 1024,
  alt_text: "Alt foo",
  title: "Title foo",
  caption: null,
  categories: [],
  tags: [],
  inherited_tags: [],
  blog_slug: "blog-foo",
  blog_title: "Blog foo",
  used_in: [],
} as unknown as MyMediaFile;

/** Synthetic blog owned by the test user. */
const ownedBlog = { id: "blog-1", slug: "blog-foo", title: "Blog foo", owner_id: "user-foo", kind: "blog" } as unknown as Blog;

beforeEach(() => {
  h.userId = "user-foo";
  apiMock.myMedia.mockReset().mockResolvedValue([media]);
  apiMock.memberOf.mockReset().mockResolvedValue([]);
  apiMock.listMine.mockReset().mockResolvedValue([ownedBlog]);
});

describe("dashboard media", () => {
  it("owner of a blog without memberships: the detail panel is editable", async () => {
    renderWithIntl(
      <ToastProvider>
        <MyMediaPage />
      </ToastProvider>,
    );
    const image = await screen.findByRole("button", { name: /Alt foo/ });
    image.click();

    const saveButton = await screen.findByRole("button", { name: "Save" });
    expect(saveButton).toBeEnabled();
    expect(screen.getByRole("button", { name: "Edit image" })).toBeEnabled();
  });
});
