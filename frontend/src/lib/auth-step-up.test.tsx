import { act, renderHook, waitFor } from "@testing-library/react";
import { NextIntlClientProvider } from "next-intl";
import { describe, expect, it, vi } from "vitest";

import { AuthProvider, useAuth } from "@/lib/auth-context";
import { askStepUp, registerStepUpPrompt, stepUpToken } from "@/lib/step-up";

const h = vi.hoisted(() => ({ userId: "u1" }));
vi.mock("next/navigation", () => ({ useRouter: () => ({ refresh: vi.fn() }) }));
vi.mock("@/i18n/actions", () => ({ setUiLocale: vi.fn() }));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  readCsrfCookie: () => null,
  api: {
    auth: {
      login: async () => ({ access_token: "access" }),
      logout: async () => undefined,
      me: async () => ({ id: h.userId }),
    },
  },
}));

describe("AuthProvider and the step-up token", () => {
  it("drops the token on logout and when another user signs in", async () => {
    const unregister = registerStepUpPrompt(async () => ({ step_up_token: "synthetic-step-up", expires_in: 300 }));
    const { result } = renderHook(() => useAuth(), {
      wrapper: ({ children }) => (
        <NextIntlClientProvider locale="en" messages={{}} timeZone="Europe/Rome">
          <AuthProvider>{children}</AuthProvider>
        </NextIntlClientProvider>
      ),
    });
    const signIn = async (id: string) => {
      h.userId = id;
      await act(() => result.current.login("a@example.com", "synthetic-password"));
      await waitFor(() => expect(result.current.user?.id).toBe(id));
    };

    await signIn("u1");
    await act(() => askStepUp());
    expect(stepUpToken()).toBe("synthetic-step-up");
    await signIn("u2");
    expect(stepUpToken()).toBeNull();

    await act(() => askStepUp());
    await act(() => result.current.logout());
    expect(stepUpToken()).toBeNull();
    unregister();
  });
});
