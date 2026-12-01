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

async function submitDetails() {
  fill("Username", "anna");
  fill("Email", "anna@example.com");
  fill("Password", "correct-horse-1");
  fill("Repeat password", "correct-horse-1");
  fireEvent.click(screen.getByRole("button", { name: "Send the code" }));
}

describe("ReaderSignupForm", () => {
  beforeEach(() => {
    Object.values(m).forEach((f) => f.mockReset());
    m.readerSignup.mockResolvedValue(undefined);
    m.readerVerify.mockResolvedValue({ id: "u1" });
    m.login.mockResolvedValue({});
  });

  it("sends the details, then verifies the code with the password and signs in", async () => {
    renderWithIntl(<ReaderSignupForm turnstileSiteKey={null} />);
    await submitDetails();
    await waitFor(() =>
      expect(m.readerSignup).toHaveBeenCalledWith({
        username: "anna",
        email: "anna@example.com",
        password: "correct-horse-1",
        captcha_token: undefined,
      }),
    );
    fill("6-digit code", "123456");
    fireEvent.click(await screen.findByRole("button", { name: "Confirm and create the account" }));
    await waitFor(() => expect(m.push).toHaveBeenCalledWith("/dashboard/profile"));
    expect(m.readerVerify).toHaveBeenCalledWith({ email: "anna@example.com", code: "123456", password: "correct-horse-1" });
    expect(m.login).toHaveBeenCalledWith("anna@example.com", "correct-horse-1");
  });

  it("does not call the API when the passwords differ", async () => {
    renderWithIntl(<ReaderSignupForm turnstileSiteKey={null} />);
    fill("Username", "anna");
    fill("Email", "anna@example.com");
    fill("Password", "correct-horse-1");
    fill("Repeat password", "other-password-2");
    expect(screen.getByRole("button", { name: "Send the code" })).toBeDisabled();
    expect(m.readerSignup).not.toHaveBeenCalled();
  });

  it("requires the captcha token when the site has a captcha", async () => {
    renderWithIntl(<ReaderSignupForm turnstileSiteKey="site-key" />);
    await submitDetails();
    expect(await screen.findByText("Complete the anti-abuse check.")).toBeTruthy();
    expect(m.readerSignup).not.toHaveBeenCalled();
  });
});
