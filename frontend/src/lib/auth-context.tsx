"use client";

import { useLocale } from "next-intl";
import { useRouter } from "next/navigation";
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

import { setUiLocale } from "@/i18n/actions";

import { ApiClientError, api, readCsrfCookie } from "./api";
import { resetStepUp } from "./step-up";
import type { CurrentUser, LoginResponse } from "./types";
import { isMfaRequired } from "./types";

interface AuthContextValue {
  user: CurrentUser | null;
  accessToken: string | null;
  loading: boolean;
  login: (email: string, password: string) => Promise<LoginResponse>;
  verifyMfa: (challenge: string, code: string) => Promise<void>;
  register: (username: string, email: string, password: string) => Promise<void>;
  logout: () => Promise<void>;
  refreshUser: () => Promise<void>;
  /** Runs an authenticated call. If the access token has expired (401), it tries
   * a refresh and retries only once. */
  authFetch: <T>(fn: (token: string) => Promise<T>) => Promise<T>;
}

const AuthContext = createContext<AuthContextValue | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<CurrentUser | null>(null);
  // The access token lives only in memory (never in localStorage). It survives
  // client-side navigation but is lost on a full reload. For this reason,
  // at startup a silent refresh is always attempted. The real refresh
  // token is in the httpOnly cookie set by the backend.
  //
  const [accessToken, setAccessToken] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const locale = useLocale();
  const router = useRouter();

  // B6: the UI language chosen in the profile (users.ui_locale) wins
  // over the cookie of this browser. It is aligned at session start.
  useEffect(() => {
    if (user?.ui_locale && user.ui_locale !== locale) {
      void setUiLocale(user.ui_locale).then(() => router.refresh());
    }
  }, [user?.ui_locale, locale, router]);

  // The step-up token belongs to one user: drop it when the user changes.
  useEffect(() => resetStepUp, [user?.id]);

  useEffect(() => {
    // Without the CSRF cookie (set and removed together with the session), the refresh
    // would always fail with 403. Skipping it saves an anonymous visitor a
    // request on every page and an error in the console.
    if (!readCsrfCookie()) {
      // eslint-disable-next-line react-hooks/set-state-in-effect
      setLoading(false);
      return;
    }
    api.auth
      .refresh()
      .then(async (session) => {
        setAccessToken(session.access_token);
        setUser(await api.auth.me(session.access_token));
      })
      .catch(() => {
        setAccessToken(null);
      })
      .finally(() => setLoading(false));
  }, []);

  const login = useCallback(async (email: string, password: string): Promise<LoginResponse> => {
    const res = await api.auth.login({ email, password });
    if (!isMfaRequired(res)) {
      setAccessToken(res.access_token);
      setUser(await api.auth.me(res.access_token));
    }
    return res;
  }, []);

  const verifyMfa = useCallback(async (challenge: string, code: string) => {
    const session = await api.auth.verifyMfa({ challenge, code });
    setAccessToken(session.access_token);
    setUser(await api.auth.me(session.access_token));
  }, []);

  const register = useCallback(async (username: string, email: string, password: string) => {
    await api.auth.register({ username, email, password });
  }, []);

  const logout = useCallback(async () => {
    try {
      await api.auth.logout();
    } catch {
      // The local session must be cleared anyway, even if the remote revocation fails
    }
    resetStepUp();
    setUser(null);
    setAccessToken(null);
  }, []);

  const refreshUser = useCallback(async () => {
    if (!accessToken) return;
    setUser(await api.auth.me(accessToken));
  }, [accessToken]);

  const authFetch = useCallback(
    async <T,>(fn: (token: string) => Promise<T>): Promise<T> => {
      if (!accessToken) throw new ApiClientError(401, "Non autenticato.");
      try {
        return await fn(accessToken);
      } catch (err) {
        if (err instanceof ApiClientError && err.status === 401) {
          const session = await api.auth.refresh();
          setAccessToken(session.access_token);
          return await fn(session.access_token);
        }
        throw err;
      }
    },
    [accessToken]
  );

  const value = useMemo(
    () => ({ user, accessToken, loading, login, verifyMfa, register, logout, refreshUser, authFetch }),
    [user, accessToken, loading, login, verifyMfa, register, logout, refreshUser, authFetch]
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error("useAuth deve essere usato dentro AuthProvider");
  return ctx;
}
