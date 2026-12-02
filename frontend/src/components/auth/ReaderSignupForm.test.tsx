import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { ReaderSignupForm } from "@/components/auth/ReaderSignupForm";
import { renderWithIntl } from "@/test/render";

const m = vi.hoisted(() => ({
  push: vi.fn(),
  login: vi.fn(),
  readerSignup: vi.fn(),
  readerVerify: vi.fn(),
}));
vi.mock("next/navigation", () => ({ useRouter: () => ({ push: m.push }) }));
// The global next/link mock in vitest.setup.ts drops className; keep it here so the link classes can be asserted.
vi.mock("next/link", async () => {
  const { createElement } = await import("react");
  return {
    default: ({ href, className, children }: { href: string; className?: string; children?: unknown }) =>
      createElement("a", { href, className }, children as never),
  };
});
vi.mock("next/script", () => ({ default: () => null }));
vi.mock("@/lib/nonce-context", () => ({ useNonce: () => null }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => ({ login: m.login }) }));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: { auth: { readerSignup: m.readerSignup, readerVerify: m.readerVerify } },
}));

function fill(label: string | RegExp, value: string) {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

async function submitEmail() {
  fill("Email", "anna@example.com");
  fireEvent.click(screen.getByRole("button", { name: "Send the code" }));
}

describe("ReaderSignupForm", () => {
  beforeEach(() => {
    Object.values(m).forEach((f) => f.mockReset());
    m.readerSignup.mockResolvedValue(undefined);
    m.readerVerify.mockResolvedValue({ id: "u1" });
    m.login.mockResolvedValue({});
  });

  it("step 1 sends only the email; step 2 sends code, username and password, then signs in", async () => {
    renderWithIntl(<ReaderSignupForm turnstileSiteKey={null} />);
    expect(screen.queryByLabelText("Username")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Password")).not.toBeInTheDocument();
    await submitEmail();
    await waitFor(() =>
      expect(m.readerSignup).toHaveBeenCalledWith({ email: "anna@example.com", captcha_token: undefined }),
    );
    await screen.findByLabelText("6-digit code");
    fill("6-digit code", "123456");
    fill("Username", "anna");
    fill("Password", "correct-horse-1");
    fill("Repeat password", "correct-horse-1");
    fireEvent.click(await screen.findByRole("button", { name: "Confirm and create the account" }));
    await waitFor(() => expect(m.push).toHaveBeenCalledWith("/dashboard/profile"));
    expect(m.readerVerify).toHaveBeenCalledWith({
      email: "anna@example.com",
      code: "123456",
      username: "anna",
      password: "correct-horse-1",
    });
    expect(m.login).toHaveBeenCalledWith("anna@example.com", "correct-horse-1");
  });

  it("does not verify when the passwords differ", async () => {
    renderWithIntl(<ReaderSignupForm turnstileSiteKey={null} />);
    await submitEmail();
    await screen.findByLabelText("6-digit code");
    fill("6-digit code", "123456");
    fill("Username", "anna");
    fill("Password", "correct-horse-1");
    fill("Repeat password", "other-password-2");
    expect(await screen.findByRole("button", { name: "Confirm and create the account" })).toBeDisabled();
    expect(m.readerVerify).not.toHaveBeenCalled();
  });

  it("goes back to the email step", async () => {
    renderWithIntl(<ReaderSignupForm turnstileSiteKey={null} />);
    await submitEmail();
    fireEvent.click(await screen.findByRole("button", { name: "Use a different email" }));
    expect(await screen.findByRole("button", { name: "Send the code" })).toBeInTheDocument();
  });

  it("requires the captcha token when the site has a captcha", async () => {
    renderWithIntl(<ReaderSignupForm turnstileSiteKey="site-key" />);
    await submitEmail();
    expect(await screen.findByText("Complete the anti-abuse check.")).toBeTruthy();
    expect(m.readerSignup).not.toHaveBeenCalled();
  });
});

describe("ReaderSignupForm legal links", () => {
  it("underlines the privacy link inside running text", () => {
    const { container } = renderWithIntl(<ReaderSignupForm turnstileSiteKey={null} />);
    const link = container.querySelector('a[href="/p/privacy"]');
    expect(link).not.toBeNull();
    expect(link?.classList.contains("underline")).toBe(true);
    expect(link?.classList.contains("no-underline")).toBe(false);
  });
});
