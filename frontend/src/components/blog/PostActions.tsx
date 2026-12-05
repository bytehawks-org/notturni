"use client";

import { useTranslations } from "next-intl";

import { useToast } from "@/components/ui/Toast";

/** Mockup 1a: "Share" (Web Share API, otherwise copies the link) and
 * "Cite" (text citation with author, title, blog, date and permalink). */
export function PostActions({
  permalink,
  title,
  citation,
}: {
  permalink: string;
  title: string;
  citation: string;
}) {
  const t = useTranslations("PostPage");
  const notify = useToast();
  const absolute = () => (permalink.startsWith("http") ? permalink : `${window.location.origin}${permalink}`);

  async function share() {
    const url = absolute();
    try {
      if (navigator.share) {
        await navigator.share({ title, url });
        return;
      }
      await navigator.clipboard.writeText(url);
      notify(t("linkCopied"));
    } catch {
      // The user cancelled the share, or the clipboard is not available. No error to show.
    }
  }

  async function cite() {
    try {
      await navigator.clipboard.writeText(`${citation} ${absolute()}`);
      notify(t("citationCopied"));
    } catch {
      notify(t("copyFailed"), "warn");
    }
  }

  const cls = "rounded-lg border border-border px-3 py-1.5 text-[13px] font-medium text-foreground hover:border-primary";
  return (
    <div className="flex items-center gap-2">
      <button type="button" onClick={share} className={cls}>
        {t("share")}
      </button>
      <button type="button" onClick={cite} className={cls}>
        {t("cite")}
      </button>
    </div>
  );
}
