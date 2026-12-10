import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ExportTab } from "@/components/dashboard/blog/ExportTab";
import { renderWithIntl } from "@/test/render";

const notify = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/Toast", () => ({ useToast: () => notify }));
// a stable `authFetch`, as in the real provider
const auth = vi.hoisted(() => ({ authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")) }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => auth }));

const exportsApi = vi.hoisted(() => ({
  list: vi.fn(),
  create: vi.fn(),
  get: vi.fn(),
  downloadUrl: (slug: string, id: string) => `http://api.test/api/v1/blogs/${slug}/exports/${id}/download`,
}));

vi.mock("@/lib/api", () => {
  class ApiClientError extends Error {
    status: number;
    constructor(status: number, message: string) {
      super(message);
      this.status = status;
    }
  }
  return { ApiClientError, api: { exports: exportsApi } };
});

const job = (over: Record<string, unknown> = {}) => ({
  id: "e1",
  format: "wordpress",
  status: "done",
  options: { content_format: "markdown", include_drafts: true, include_media: true },
  items_count: 3,
  media_count: 2,
  media_skipped: 1,
  file_size: 3 * 1024 * 1024,
  downloadable: true,
  error: null,
  created_at: "2026-01-01T00:00:00Z",
  started_at: null,
  finished_at: null,
  expires_at: "2026-01-08T00:00:00Z",
  ...over,
});

beforeEach(() => {
  exportsApi.list.mockReset();
  exportsApi.create.mockReset();
  notify.mockReset();
});

afterEach(() => vi.unstubAllGlobals());

describe("ExportTab", () => {
  it("lists the exports with counts and downloads a ready archive with the token", async () => {
    exportsApi.list.mockResolvedValue([job(), job({ id: "e2", status: "expired", downloadable: false, format: "csv", media_skipped: 0 })]);
    const fetchMock = vi.fn(async () => ({ ok: true, status: 200, blob: async () => new Blob(["zip"]) }));
    vi.stubGlobal("fetch", fetchMock);
    const createObjectURL = vi.fn(() => "blob:x");
    vi.stubGlobal("URL", Object.assign(URL, { createObjectURL, revokeObjectURL: vi.fn() }));
    const user = userEvent.setup();
    renderWithIntl(<ExportTab blogSlug="foo" />);

    expect(await screen.findByText(/3 posts · 2 images · 3.0 MB/)).toBeInTheDocument();
    expect(screen.getByText(/1 image left as a link/)).toBeInTheDocument();
    expect(screen.getByText(/· Expired/)).toBeInTheDocument();
    const buttons = screen.getAllByRole("button", { name: "Download" });
    expect(buttons).toHaveLength(1);
    await user.click(buttons[0]);
    await waitFor(() => expect(fetchMock).toHaveBeenCalled());
    expect(screen.queryByText("Download failed. Try again.")).toBeNull();
    await waitFor(() => expect(createObjectURL).toHaveBeenCalled());
    expect(fetchMock).toHaveBeenCalledWith("http://api.test/api/v1/blogs/foo/exports/e1/download", {
      headers: { Authorization: "Bearer tok" },
    });
  });

  it("says the module is off when the routes are missing", async () => {
    const { ApiClientError } = await import("@/lib/api");
    exportsApi.list.mockRejectedValue(new (ApiClientError as unknown as new (s: number, m: string) => Error)(404, "x"));
    renderWithIntl(<ExportTab blogSlug="foo" />);
    expect(await screen.findByText(/export module off/)).toBeInTheDocument();
  });

  it("starts an export with the options of the format", async () => {
    exportsApi.list.mockResolvedValue([]);
    exportsApi.create.mockResolvedValue(job({ status: "queued", downloadable: false, format: "json" }));
    const user = userEvent.setup();
    renderWithIntl(<ExportTab blogSlug="foo" />);
    await screen.findByText("No exports.");

    expect(screen.queryByText("Text format")).not.toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Format"), "json");
    await user.click(screen.getByRole("radio", { name: "HTML" }));
    // first switch: drafts and texts under review
    await user.click(screen.getAllByRole("switch")[0]);
    await user.click(screen.getByRole("button", { name: "Prepare the archive" }));

    await waitFor(() => expect(exportsApi.create).toHaveBeenCalledTimes(1));
    expect(exportsApi.create.mock.calls[0][2]).toEqual({
      format: "json",
      content_format: "html",
      include_drafts: false,
      include_media: true,
    });
    expect(notify).toHaveBeenCalledWith("Export started.");
    expect(await screen.findByText(/· Queued/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Prepare the archive" })).toBeDisabled();
  });
});
