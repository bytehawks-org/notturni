import type { NextConfig } from "next";
import createNextIntlPlugin from "next-intl/plugin";

const withNextIntl = createNextIntlPlugin("./src/i18n/request.ts");

const nextConfig: NextConfig = {
  output: "standalone",
  experimental: {
    // Inline CSS in the HTML instead of blocking <link> tags. It is about 22 KB (Tailwind), and readers of an
    // article often arrive from outside, with a cold cache. See the Next docs on "inlineCss".
    inlineCss: true,
  },
};

export default withNextIntl(nextConfig);
