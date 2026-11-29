"use client";

import { useTranslations } from "next-intl";
import Link from "next/link";

import { FollowBlogButton } from "@/components/blog/FollowBlogButton";
import { ReportButton } from "@/components/blog/ReportDialog";
import { useSiteFlags } from "@/components/SiteConfigProvider";
import { ThemeToggle } from "@/components/ThemeToggle";
import { useAuth } from "@/lib/auth-context";

/** Azioni a destra nell'header pubblico del blog (mockup 1a/3f): tema, accesso/dashboard, segui. */
export function BlogHeaderActions({ slug }: { slug: string }) {
  const { user, loading } = useAuth();
  const { isSolo } = useSiteFlags();
  const t = useTranslations("Site");
  // solo + autenticato: nessuna "Segnala" (vedi ReportButton)
  const hideReport = isSolo && !!user;
  return (
    <>
      <span className="hidden sm:inline-flex">
        <ThemeToggle />
      </span>
      {!loading &&
        (user ? (
          <Link href="/dashboard" className="hidden text-muted no-underline hover:text-foreground sm:inline">
            {t("dashboard")}
          </Link>
        ) : (
          <Link href="/login" className="text-muted no-underline hover:text-foreground">
            {t("signIn")}
          </Link>
        ))}
      <FollowBlogButton slug={slug} />
      {!hideReport && (
        <span className="hidden sm:inline-flex">
          <ReportButton target={{ type: "blog", slug }} />
        </span>
      )}
    </>
  );
}
