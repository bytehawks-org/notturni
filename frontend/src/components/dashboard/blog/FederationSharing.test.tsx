import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { FederationSharing } from "@/components/dashboard/blog/FederationSharing";
import { api, ApiClientError } from "@/lib/api";
import en from "@/messages/en.json";
import { renderWithIntl } from "@/test/render";
import type { FederationSharingReason } from "@/lib/types";

const authFetch = vi.hoisted(() => (fn: (token: string) => unknown) => Promise.resolve(fn("tok")));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => ({ authFetch }) }));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {
    constructor(public status: number, message: string, public code?: string) {
      super(message);
    }
  },
  api: { federation: { spaceSharing: vi.fn(), updateSpaceSharing: vi.fn() } },
}));

const get = vi.mocked(api.federation.spaceSharing);
const put = vi.mocked(api.federation.updateSpaceSharing);
const off = { shared: false, effective: false, reason: "not_enabled" as const };

beforeEach(() => vi.resetAllMocks());

describe("FederationSharing", () => {
  it.each([404, 403])("renders nothing on %i", async (status) => {
    get.mockRejectedValue(new ApiClientError(status, "no"));
    const { container } = renderWithIntl(<FederationSharing blogSlug="foo" />);
    await act(async () => {});
    expect(container).toBeEmptyDOMElement();
  });

  it("shows an error for other failures", async () => {
    get.mockRejectedValue(new ApiClientError(500, "boom"));
    renderWithIntl(<FederationSharing blogSlug="foo" />);
    expect(await screen.findByText(en.FederationSharing.error)).toBeInTheDocument();
  });

  it.each(Object.keys(en.FederationSharing.reasons) as FederationSharingReason[])("translates the reason %s", async (reason) => {
    get.mockResolvedValue({ shared: true, effective: false, reason });
    renderWithIntl(<FederationSharing blogSlug="foo" />);
    expect(await screen.findByRole("status")).toHaveTextContent(en.FederationSharing.reasons[reason]);
    expect(screen.getByText(en.FederationSharing.note)).toBeInTheDocument();
  });

  it("switches sharing on and shows the effective state", async () => {
    get.mockResolvedValue(off);
    put.mockResolvedValue({ shared: true, effective: true, reason: null });
    renderWithIntl(<FederationSharing blogSlug="foo" />);
    await userEvent.click(await screen.findByRole("switch"));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(en.FederationSharing.effective));
    expect(put).toHaveBeenCalledWith("tok", "foo", true);
    expect(screen.getByRole("switch")).toHaveAttribute("aria-checked", "true");
  });

  it("explains a 409 and reloads the reason", async () => {
    get.mockResolvedValueOnce(off).mockResolvedValueOnce({ shared: false, effective: false, reason: "paused" });
    put.mockRejectedValue(new ApiClientError(409, "detail", "space_not_shareable"));
    renderWithIntl(<FederationSharing blogSlug="foo" />);
    await userEvent.click(await screen.findByRole("switch"));
    expect(await screen.findByText(en.FederationSharing.notShareable)).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(en.FederationSharing.reasons.paused));
    expect(screen.getByRole("switch")).toHaveAttribute("aria-checked", "false");
  });
});
