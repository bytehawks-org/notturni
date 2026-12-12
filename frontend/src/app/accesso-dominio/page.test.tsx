import { screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import DomainSignInPage from "@/app/accesso-dominio/page";
import { renderWithIntl } from "@/test/render";

const params = vi.hoisted(() => ({ value: new URLSearchParams() }));
vi.mock("next/navigation", () => ({ useSearchParams: () => params.value }));
const api = vi.hoisted(() => ({ redeemDomainHandoff: vi.fn() }));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: { auth: api },
}));

const replace = vi.fn();

beforeEach(() => {
  replace.mockReset();
  api.redeemDomainHandoff.mockReset();
  vi.stubGlobal("location", { ...window.location, replace });
});

afterEach(() => vi.unstubAllGlobals());

describe("domain sign-in page", () => {
  it("redeems the code and reloads the page asked for", async () => {
    params.value = new URLSearchParams("code=abc&next=/post-1");
    api.redeemDomainHandoff.mockResolvedValue({ access_token: "t", token_type: "bearer" });
    renderWithIntl(<DomainSignInPage />);
    await waitFor(() => expect(replace).toHaveBeenCalledWith("/post-1"));
    expect(api.redeemDomainHandoff).toHaveBeenCalledWith("abc");
  });

  it("never follows a next address of another site", async () => {
    params.value = new URLSearchParams("code=abc&next=//evil.example.net");
    api.redeemDomainHandoff.mockResolvedValue({ access_token: "t", token_type: "bearer" });
    renderWithIntl(<DomainSignInPage />);
    await waitFor(() => expect(replace).toHaveBeenCalledWith("/"));
  });

  it("shows the error of a used or expired code", async () => {
    params.value = new URLSearchParams("code=abc");
    api.redeemDomainHandoff.mockRejectedValue(new Error("x"));
    renderWithIntl(<DomainSignInPage />);
    expect(await screen.findByText("Sign-in on the domain failed.")).toBeTruthy();
    expect(replace).not.toHaveBeenCalled();
  });
});
