"use client";

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { isDaytime } from "./sun";

export type ThemeMode = "light" | "dark" | "auto";
export type ResolvedTheme = "light" | "dark";

interface ThemeContextValue {
  mode: ThemeMode;
  resolved: ResolvedTheme;
  setMode: (mode: ThemeMode) => void;
  /** `true` if the "auto" mode is using real sunrise/sunset times (geolocation
   * granted) instead of the fallback to the system preferences. */
  autoUsesLocation: boolean;
}

const STORAGE_KEY = "notturni_theme_mode";
const RECHECK_INTERVAL_MS = 10 * 60 * 1000; // 10 minuti: sufficiente a cogliere alba/tramonto senza sprecare risorse

const ThemeContext = createContext<ThemeContextValue | null>(null);

function prefersDarkFallback(): ResolvedTheme {
  if (typeof window === "undefined" || !window.matchMedia) return "light";
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [mode, setModeState] = useState<ThemeMode>("auto");
  const [resolved, setResolved] = useState<ResolvedTheme>("light");
  const [autoUsesLocation, setAutoUsesLocation] = useState(false);
  const [hydrated, setHydrated] = useState(false);
  const askPermissionRef = useRef(false);

  // Hydration from localStorage: not available on the server, so it must be
  // read here and not with a "lazy" initial state
  useEffect(() => {
    const stored = window.localStorage.getItem(STORAGE_KEY) as ThemeMode | null;
    if (stored === "light" || stored === "dark" || stored === "auto") {
      // eslint-disable-next-line react-hooks/set-state-in-effect
      setModeState(stored);
    }
    setHydrated(true);
  }, []);

  const followSystemTheme = useCallback(() => {
    setAutoUsesLocation(false);
    setResolved(prefersDarkFallback());
  }, []);

  const resolveFromLocation = useCallback(() => {
    navigator.geolocation.getCurrentPosition(
      (position) => {
        // The position stays only in memory for this calculation. It is
        // never saved or sent to the backend
        const { latitude, longitude } = position.coords;
        setAutoUsesLocation(true);
        setResolved(isDaytime(new Date(), latitude, longitude) ? "light" : "dark");
      },
      followSystemTheme,
      { timeout: 8000, maximumAge: RECHECK_INTERVAL_MS }
    );
  }, [followSystemTheme]);

  /** "Automatico" (automatic). The location permission is requested only after an
   * explicit gesture (`askPermission`, the click on the selector). On every page
   * load, a prompt would be intrusive for the reader and suspicious for
   * browsers (Lighthouse "geolocation-on-start"). Without a gesture, the location
   * is used only if the permission was already granted. Otherwise the
   * system theme is followed. */
  const applyAuto = useCallback(
    (askPermission = false) => {
      if (!navigator.geolocation) {
        followSystemTheme();
        return;
      }
      if (askPermission) {
        resolveFromLocation();
        return;
      }
      if (!navigator.permissions?.query) {
        followSystemTheme();
        return;
      }
      navigator.permissions
        .query({ name: "geolocation" })
        .then((status) => (status.state === "granted" ? resolveFromLocation() : followSystemTheme()))
        .catch(followSystemTheme);
    },
    [resolveFromLocation, followSystemTheme]
  );

  useEffect(() => {
    if (!hydrated) return;

    if (mode !== "auto") {
      // eslint-disable-next-line react-hooks/set-state-in-effect
      setAutoUsesLocation(false);
      setResolved(mode);
      return;
    }

    // The click on "Automatico" is the gesture that authorizes the location request
    applyAuto(askPermissionRef.current);
    askPermissionRef.current = false;
    const interval = window.setInterval(() => applyAuto(), RECHECK_INTERVAL_MS);
    const onVisible = () => {
      if (document.visibilityState === "visible") applyAuto();
    };
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      window.clearInterval(interval);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [mode, hydrated, applyAuto]);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", resolved);
  }, [resolved]);

  const setMode = useCallback(
    (next: ThemeMode) => {
      if (next === "auto" && mode === "auto") {
        // Already in automatic mode: the effect does not restart, so the gesture must be used here
        applyAuto(true);
      } else {
        askPermissionRef.current = next === "auto";
      }
      setModeState(next);
      window.localStorage.setItem(STORAGE_KEY, next);
    },
    [mode, applyAuto]
  );

  const value = useMemo(
    () => ({ mode, resolved, setMode, autoUsesLocation }),
    [mode, resolved, setMode, autoUsesLocation]
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useTheme deve essere usato dentro ThemeProvider");
  return ctx;
}
