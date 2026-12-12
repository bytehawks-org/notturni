"use client";

import { useTranslations } from "next-intl";
import { usePathname, useRouter } from "next/navigation";
import { useEffect } from "react";

import { StepUpDialogHost } from "@/components/admin/StepUpDialog";
import { DashboardShell, type NavItem } from "@/components/shell/DashboardShell";
import { UiLanguagePicker } from "@/components/shell/UiLanguagePicker";
import { ThemeToggle } from "@/components/ThemeToggle";
import { Button } from "@/components/ui/Button";
import { useModules, useSiteFlags } from "@/components/SiteConfigProvider";
import { useAuth } from "@/lib/auth-context";
import { usePrimaryBlogSlug } from "@/lib/primary-blog-client";
import { spaceHref } from "@/lib/site";
import { PLATFORM_ADMIN_ROLES, PLATFORM_MODERATION_ROLES } from "@/lib/types";

// Slug of the blog being edited, when the current page is
// nested under /dashboard/blogs/{slug}/... It is used only to show the
// "vedi il blog" link in DashboardShell. It has no other effect on routing.
const BLOG_CONTEXT_RE = /^\/dashboard\/blogs\/([^/]+)/;

/** Dashboard entries that belong to an optional module: hidden when the module is off. */
const DASHBOARD_ITEM_MODULES: Record<string, string> = {
  "/dashboard/pubblicazioni": "publications",
  "/dashboard/bibliografia": "notes",
  "/dashboard/mappa": "graph",
  "/dashboard/frammenti": "fragments",
};

export default function DashboardLayout({ children }: { children: React.ReactNode }) {
  const router = useRouter();
  const pathname = usePathname();
  const { user, loading, logout } = useAuth();
  const t = useTranslations("Nav");
  const tc = useTranslations("Common");
  const currentBlogSlug = BLOG_CONTEXT_RE.exec(pathname)?.[1];
  const primarySlug = usePrimaryBlogSlug();
  const { isSolo } = useSiteFlags();
  const moduleActive = useModules();

  useEffect(() => {
    if (!loading && !user) {
      router.replace("/login");
    }
  }, [loading, user, router]);

  const isReader = user?.is_reader === true;
  const onProfile = pathname === "/dashboard/profile" || pathname.startsWith("/dashboard/profile/");

  // A reader sees only the profile area: any other dashboard page goes back to it.
  // Hiding is not authorization: the backend answers 403 on the other routes.
  useEffect(() => {
    if (!loading && isReader && !onProfile) {
      router.replace("/dashboard/profile");
    }
  }, [loading, isReader, onProfile, router]);

  if (loading || !user || (isReader && !onProfile)) {
    return (
      <main className="flex flex-1 items-center justify-center">
        <p className="text-sm text-muted">{tc("loading")}</p>
      </main>
    );
  }

  const isAdmin = PLATFORM_ADMIN_ROLES.includes(user.platform_role);
  const isModerator = PLATFORM_MODERATION_ROLES.includes(user.platform_role);

  // Sections: see DashboardShell (the group title appears only if there is a visible item).
  const readerItems: NavItem[] = [
    { href: "/dashboard/profile", label: t("readerArea"), icon: "◯", mobile: true, section: t("sectionAccount") },
  ];
  const allItems: NavItem[] = isReader ? readerItems : [
    { href: "/dashboard", label: t("myBlogs"), icon: "✎", mobile: true, section: t("sectionContent") },
    { href: "/dashboard/post", label: t("posts"), icon: "▤", mobile: true, section: t("sectionContent") },
    { href: "/dashboard/pubblicazioni", label: t("publications"), icon: "▥", mobile: true, section: t("sectionContent") },
    { href: "/dashboard/media", label: t("media"), icon: "▣", mobile: true, section: t("sectionContent") },
    { href: "/dashboard/bibliografia", label: t("bibliography"), icon: "❦", mobile: true, section: t("sectionArchive") },
    { href: "/dashboard/link", label: t("links"), icon: "⛓", mobile: true, section: t("sectionArchive") },
    { href: "/dashboard/mappa", label: t("map"), icon: "◎", mobile: false, section: t("sectionArchive") },
    // Solo mode: no fragments (see FragmentReader and app/dashboard/frammenti)
    ...(isSolo ? [] : [{ href: "/dashboard/frammenti", label: t("fragments"), icon: "❝", mobile: true, section: t("sectionArchive") } as NavItem]),
    { href: "/dashboard/profile", label: t("profile"), icon: "◯", mobile: true, section: t("sectionAccount") },
    { href: "/dashboard/token", label: t("apiTokens"), icon: "◈", mobile: true, section: t("sectionAccount") },
    // Footer link, separate from the rest of the menu (admins and moderators only)
    ...(isAdmin || isModerator
      ? [{ href: "/admin", label: t("administrationShort"), icon: "⚙", mobile: true, separated: true } as NavItem]
      : []),
  ];
  // entries of an optional module that is off are hidden (its routes answer 404)
  const items = allItems.filter((i) => !DASHBOARD_ITEM_MODULES[i.href] || moduleActive(DASHBOARD_ITEM_MODULES[i.href]));

  return (
    <div className="flex flex-1 flex-col">
      {/* Mobile only: the sidebar with account/logout is hidden below lg,
          and the DashboardShell tab bar leaves no space for a footer —
          senza questa barra Esci sarebbe irraggiungibile su schermi piccoli. */}
      <div className="flex items-center justify-between border-b border-border px-5 py-3 text-sm lg:hidden">
        <span className="truncate text-muted">{user.username}</span>
        <div className="flex items-center gap-3">
          <ThemeToggle />
          <Button variant="secondary" size="sm" onClick={() => logout().then(() => router.push("/login"))}>
            {tc("signOut")}
          </Button>
        </div>
      </div>
      <DashboardShell
        items={items}
        platformLink={{ href: "/", label: t("backToPlatform") }}
        blogLink={currentBlogSlug ? { href: spaceHref(currentBlogSlug, "", primarySlug), label: t("viewCurrentBlog", { slug: currentBlogSlug }) } : undefined}
        footer={(collapsed) =>
          collapsed ? (
            <div className="flex flex-col items-center gap-2 px-1">
              <div className="flex flex-wrap justify-center gap-1">
                <ThemeToggle />
              </div>
              <UiLanguagePicker className="w-full" />
              <button
                type="button"
                onClick={() => logout().then(() => router.push("/login"))}
                title={tc("signOut")}
                aria-label={tc("signOut")}
                className="flex h-8 w-8 items-center justify-center rounded-lg text-muted hover:bg-foreground/5 hover:text-foreground"
              >
                <span aria-hidden="true">⏻</span>
              </button>
            </div>
          ) : (
            <div className="flex flex-col gap-3 px-3 text-sm">
              <div className="flex items-center justify-between">
                <span className="truncate text-muted">{user.username}</span>
                <ThemeToggle />
              </div>
              <UiLanguagePicker className="w-full" />
              <Button variant="secondary" size="sm" onClick={() => logout().then(() => router.push("/login"))}>
                {tc("signOut")}
              </Button>
            </div>
          )
        }
      >
        {children}
      </DashboardShell>
      {/* Changing the MFA of a Super Admin (profile page) needs step-up. */}
      <StepUpDialogHost />
    </div>
  );
}
