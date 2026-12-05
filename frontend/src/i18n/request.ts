import { getRequestConfig } from "next-intl/server";
import { cookies, headers } from "next/headers";

import { applySiteTexts } from "@/lib/site-texts";
import { siteConfig } from "@/lib/site";
import { revalidateTags } from "@/lib/revalidate";

import { FALLBACK_LOCALE, LOCALE_COOKIE, isLocale, type Locale } from "./config";

/**
 * Resolves the UI language (no language segment in the
 * URL: the content already has its own locale/slug model):
 *   1. cookie set by the selector in the header or by the profile
 *   2. platform default (`GET /api/v1/config`, `platform_config.default_locale`)
 *   3. Accept-Language, only among the supported languages
 *   4. FALLBACK_LOCALE
 * The per-account preference (`users.ui_locale`) is copied into the cookie
 * by the client at login and when it changes (AuthProvider/UiLanguagePicker). The
 * server does not have the access token, which lives only in memory in the browser.
 */
const BACKEND_INTERNAL_URL =
  process.env.NOCT_BACKEND_INTERNAL_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8000";

async function platformDefaultLocale(): Promise<Locale | undefined> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/config`, { next: { revalidate: 300 } });
    if (!res.ok) return undefined;
    const data = (await res.json()) as { default_locale?: string };
    return isLocale(data.default_locale) ? data.default_locale : undefined;
  } catch {
    return undefined;
  }
}
/** Texts rewritten by the administrators for this language. On error, the defaults are used. */
async function siteTextOverrides(locale: Locale): Promise<Record<string, unknown>> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/site-texts?locale=${locale}`, {
      next: { revalidate: 60, tags: [revalidateTags.siteTexts()] },
    });
    if (!res.ok) return {};
    const data = (await res.json()) as { texts?: Record<string, unknown> };
    return data.texts ?? {};
  } catch {
    return {};
  }
}

/** The messages are written with the default name and domain ("Notturni", "notturni.eu"). On the instance
 * they are replaced with the configured ones (`NOCT_SITE_NAME`, host of `NOCT_SITE_URL`). Applied to the
 * base messages, before the texts rewritten by the administrators. */
function brandMessages<T>(messages: T): T {
  const { siteName, siteUrl } = siteConfig();
  const host = new URL(siteUrl).hostname;
  if (siteName === "Notturni" && host === "notturni.eu") return messages;
  return JSON.parse(
    JSON.stringify(messages).replaceAll("Notturni", siteName).replaceAll("notturni.eu", host),
  ) as T;
}

export default getRequestConfig(async () => {
  const fromCookie = (await cookies()).get(LOCALE_COOKIE)?.value;
  let locale: Locale | undefined = isLocale(fromCookie) ? fromCookie : undefined;
  if (!locale) locale = await platformDefaultLocale();
  if (!locale) {
    const acceptLanguage = (await headers()).get("accept-language") ?? "";
    locale = acceptLanguage
      .split(",")
      .map((part) => part.trim().slice(0, 2).toLowerCase())
      .find(isLocale);
  }
  locale ??= FALLBACK_LOCALE;
  return {
    locale,
    messages: applySiteTexts(brandMessages((await import(`../messages/${locale}.json`)).default), await siteTextOverrides(locale)),
    timeZone: "Europe/Rome",
  };
});
