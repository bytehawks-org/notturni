"use server";

import { cookies } from "next/headers";

import { LOCALE_COOKIE, isLocale } from "./config";

/** Changes only the UI language (cookie, 1 year). Called by the
 * selector in the header and by the profile. `users.ui_locale` (B6) will be added here. */
export async function setUiLocale(locale: string): Promise<void> {
  if (!isLocale(locale)) return;
  (await cookies()).set(LOCALE_COOKIE, locale, { path: "/", maxAge: 60 * 60 * 24 * 365, sameSite: "lax" });
}
