import type { Metadata, Viewport } from "next";
import { NextIntlClientProvider } from "next-intl";
import { getLocale, getMessages } from "next-intl/server";
import { headers } from "next/headers";
import Script from "next/script";

import { LightboxProvider } from "@/components/Lightbox";
import { CodeCopyProvider } from "@/components/blog/CodeCopyProvider";
import { CarouselProvider } from "@/components/blog/CarouselProvider";
import { MermaidProvider } from "@/components/blog/MermaidProvider";
import { ToastProvider } from "@/components/ui/Toast";
import { AuthProvider } from "@/lib/auth-context";
import { NonceProvider } from "@/lib/nonce-context";
import { getActiveModules, getPrimaryBlogSlug, getSiteSeo } from "@/lib/server-api";
import { SiteConfigProvider } from "@/components/SiteConfigProvider";
import { siteConfig, siteUrl } from "@/lib/site";
import { ThemeProvider } from "@/lib/theme-context";

import "./fonts.css";
import "./globals.css";

const DEFAULT_ICON = "/notturni-default-favicon.png";

const DEFAULT_DESCRIPTION =
  "Piattaforma opensource di microblogging e newsletter, multilingua ed EU-centrica.";

/** `it` → `it_IT`, `en` → `en_US`: the format Open Graph expects. */
const OG_LOCALES: Record<string, string> = { it: "it_IT", en: "en_US", de: "de_DE", fr: "fr_FR", es: "es_ES" };

/** Portal meta tags, from the settings in `/admin/seo` (module `branding`) in the visitor's language. If the
 * module is off or the backend does not respond, the default values stay. */
export async function generateMetadata(): Promise<Metadata> {
  const locale = await getLocale();
  const seo = await getSiteSeo(locale);
  const siteName = seo?.site_name || siteConfig().siteName;
  const description = seo?.description || DEFAULT_DESCRIPTION;
  const other: Record<string, string> = {};
  if (seo?.bing_verification) other["msvalidate.01"] = seo.bing_verification;
  for (const m of seo?.extra_meta ?? []) other[m.name] = m.content;
  const social = seo?.social_image_url ? [{ url: seo.social_image_url }] : undefined;
  return {
    // Resolves the relative paths that child pages pass to `openGraph.images` and `alternates.canonical`.
    // Without this, Next would leave them relative in the final HTML, which is invalid for external Open Graph consumers.
    metadataBase: new URL(siteUrl()),
    title: { default: seo?.title || siteName, template: `%s · ${siteName}` },
    description,
    keywords: seo?.keywords || undefined,
    applicationName: siteName,
    manifest: "/manifest.webmanifest",
    // Without icons from /admin/seo, the default PNG (public/) stays. Space pages replace it.
    icons:
      seo && seo.icons.length > 0
        ? { icon: seo.icons, apple: seo.apple_touch_icon ?? undefined }
        : { icon: DEFAULT_ICON },
    robots: seo?.noindex ? { index: false, follow: false } : undefined,
    verification: {
      google: seo?.google_verification || undefined,
      yandex: seo?.yandex_verification || undefined,
      other: Object.keys(other).length > 0 ? other : undefined,
    },
    openGraph: { siteName, type: "website", locale: OG_LOCALES[locale] ?? locale, description, images: social },
    twitter: { card: social ? "summary_large_image" : "summary", site: seo?.twitter_site || undefined, images: social?.map((i) => i.url) },
  };
}

export async function generateViewport(): Promise<Viewport> {
  const seo = await getSiteSeo(await getLocale());
  return seo?.theme_color ? { themeColor: seo.theme_color } : {};
}

export default async function RootLayout({ children }: LayoutProps<"/">) {
  // UI language (src/i18n/request.ts): cookie → Accept-Language → fallback.
  const locale = await getLocale();
  const messages = await getMessages();
  // Name shown in the UI: `/admin/seo` (per language) → NOCT_SITE_NAME → "Notturni". Site and
  // API URLs are resolved at runtime (lib/site.ts), not bundled.
  const seo = await getSiteSeo(locale);
  const config = { ...siteConfig(), siteName: seo?.site_name || siteConfig().siteName };
  // Primary blog slug (solo mode; `null` in platform mode). The server needs it in the first render, without a client-side fetch.
  const [primarySlug, modules] = await Promise.all([getPrimaryBlogSlug(), getActiveModules()]);
  // CSP nonce of the current request (proxy.ts). `'self'` is not enough for inline
  // scripts, neither ours nor those that Next injects for hydration. Pass it explicitly to every <Script>.
  const nonce = (await headers()).get("x-nonce");
  return (
    <html
      lang={locale}
      className="h-full antialiased"
    >
      <body className="min-h-full flex flex-col bg-background text-foreground font-sans">
        {/* External file (public/theme-init.js), not inline. It is still
            subject to script-src, so it needs the nonce. */}
        <Script src="/theme-init.js" strategy="beforeInteractive" nonce={nonce ?? undefined} />
        <NonceProvider nonce={nonce}>
          <NextIntlClientProvider locale={locale} messages={messages}>
            <SiteConfigProvider config={config} primarySlug={primarySlug} modules={modules}>
            <ThemeProvider>
              <AuthProvider>
                <ToastProvider>
                  <LightboxProvider>{children}</LightboxProvider>
                  <CodeCopyProvider />
                  <MermaidProvider />
                  <CarouselProvider />
                </ToastProvider>
              </AuthProvider>
            </ThemeProvider>
            </SiteConfigProvider>
          </NextIntlClientProvider>
        </NonceProvider>
      </body>
    </html>
  );
}
