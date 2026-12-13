"use client";

import Link from "next/link";
import { useTranslations } from "next-intl";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";

import { StepUpDialogHost } from "@/components/admin/StepUpDialog";
import { useModules } from "@/components/SiteConfigProvider";
import { DashboardShell, type NavItem } from "@/components/shell/DashboardShell";
import { ThemeToggle } from "@/components/ThemeToggle";
import { Button } from "@/components/ui/Button";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { PLATFORM_ADMIN_ROLES, PLATFORM_MODERATION_ROLES } from "@/lib/types";

/** Admin entries that belong to an optional module: hidden when the module is off. */
const ADMIN_ITEM_MODULES: Record<string, string> = {
  "/admin/pagine": "pages",
  "/admin/moderazione-commenti": "comments",
  "/admin/legale": "legal",
  "/admin/impaginazione": "layouts",
  "/admin/domini": "custom_domains",
  "/admin/snippet": "snippets",
  "/admin/newsletter": "newsletter",
  "/admin/git-sync": "git_sync",
  "/admin/federazione": "federation",
  "/admin/gdpr": "gdpr",
};

export default function AdminLayout({ children }: { children: React.ReactNode }) {
  const router = useRouter();
  const moduleActive = useModules();
  const { user, loading, logout, authFetch } = useAuth();
  const t = useTranslations("Nav");
  const tc = useTranslations("Common");
  const [deploymentMode, setDeploymentMode] = useState<"solo" | "platform" | null>(null);

  useEffect(() => {
    if (!loading && !user) {
      router.replace("/login");
    }
  }, [loading, user, router]);

  useEffect(() => {
    api.config
      .get()
      .then((config) => setDeploymentMode(config.deployment_mode))
      .catch(() => setDeploymentMode("platform"));
  }, []);

  const isAdmin = !!user && PLATFORM_ADMIN_ROLES.includes(user.platform_role);
  const isSuperAdmin = user?.platform_role === "super_admin";
  const [federationEnabled, setFederationEnabled] = useState(false);

  // The list of active modules is part of the super admin configuration only.
  useEffect(() => {
    if (!isSuperAdmin) return;
    authFetch((token) => api.admin.getConfig(token))
      .then((config) => setFederationEnabled(config.infrastructure.modules.includes("federation")))
      .catch(() => setFederationEnabled(false));
  }, [isSuperAdmin, authFetch]);
  const isModerator = !!user && PLATFORM_MODERATION_ROLES.includes(user.platform_role);

  useEffect(() => {
    if (!loading && user && !isAdmin && !isModerator) {
      router.replace("/dashboard");
    }
  }, [loading, user, isAdmin, isModerator, router]);

  if (loading || !user || (!isAdmin && !isModerator)) {
    return (
      <main className="flex flex-1 items-center justify-center">
        <p className="text-sm text-muted">{tc("loading")}</p>
      </main>
    );
  }

  // Sections: see DashboardShell (the group title appears only if there is a visible item).
  const allItems: NavItem[] = [
    ...(isAdmin ? [{ href: "/admin/pagine", label: t("pages"), icon: "▤", mobile: true, section: t("sectionContent") } as NavItem] : []),
    ...(isAdmin ? [{ href: "/admin/blog", label: t("allBlogs"), icon: "✎", mobile: true, section: t("sectionContent") } as NavItem] : []),
    ...(isAdmin ? [{ href: "/admin/moderazione", label: t("moderation"), icon: "◔", mobile: true, section: t("sectionModeration") } as NavItem] : []),
    ...(isModerator
      ? [{ href: "/admin/moderazione-commenti", label: t("comments"), icon: "◔", mobile: true, section: t("sectionModeration") } as NavItem]
      : []),
    ...(isAdmin && deploymentMode !== "solo"
      ? [{ href: "/admin/utenti", label: t("users"), icon: "◯", mobile: true, section: t("sectionUsers") } as NavItem]
      : []),
    ...(user.platform_role === "super_admin" && deploymentMode === "solo"
      ? [{ href: "/admin/utenti/nuovo", label: t("collaborators"), icon: "◯", mobile: true, section: t("sectionUsers") } as NavItem]
      : []),
    ...(isAdmin ? [{ href: "/admin/seo", label: t("seo"), icon: "◈", mobile: false, section: t("sectionSite") } as NavItem] : []),
    ...(isAdmin && deploymentMode !== "solo"
      ? [{ href: "/admin/testi", label: t("texts"), icon: "¶", mobile: false, section: t("sectionSite") } as NavItem]
      : []),
    ...(isAdmin ? [{ href: "/admin/legale", label: t("legal"), icon: "§", mobile: false, section: t("sectionSite") } as NavItem] : []),
    ...(isAdmin && deploymentMode !== "solo"
      ? [{ href: "/admin/impaginazione", label: t("layout"), icon: "▤", mobile: false, section: t("sectionSite") } as NavItem]
      : []),
    ...(isAdmin && deploymentMode !== "solo"
      ? [{ href: "/admin/domini", label: t("domains"), icon: "◎", mobile: false, section: t("sectionSite") } as NavItem]
      : []),
    ...(isAdmin ? [{ href: "/admin/snippet", label: t("snippets"), icon: "⧉", mobile: false, section: t("sectionSite") } as NavItem] : []),
    ...(isAdmin ? [{ href: "/admin/newsletter", label: t("newsletter"), icon: "✉", mobile: true, section: t("sectionSite") } as NavItem] : []),
    ...(user.platform_role === "super_admin"
      ? [{ href: "/admin/impostazioni", label: t("platformSettings"), icon: "⚙", mobile: false, section: t("sectionSystem") } as NavItem]
      : []),
    ...(user.platform_role === "super_admin"
      ? [{ href: "/admin/moduli", label: t("modules"), icon: "▦", mobile: false, section: t("sectionSystem") } as NavItem]
      : []),
    ...(user.platform_role === "super_admin"
      ? [{ href: "/admin/git-sync", label: t("gitSync"), icon: "⑂", mobile: false, section: t("sectionSystem") } as NavItem]
      : []),
    ...(isSuperAdmin && federationEnabled
      ? [{ href: "/admin/federazione", label: t("federation"), icon: "⇄", mobile: false, section: t("sectionSystem") } as NavItem]
      : []),
    ...(isAdmin ? [{ href: "/admin/registro", label: t("register"), icon: "≡", mobile: true, section: t("sectionSystem") } as NavItem] : []),
    ...(isAdmin ? [{ href: "/admin/gdpr", label: t("gdprRequests"), icon: "⚖", mobile: false, section: t("sectionSystem") } as NavItem] : []),
    ...(user.platform_role === "super_admin" && deploymentMode === "solo"
      ? [{ href: "/admin/setup", label: t("setup"), icon: "✦", mobile: false, section: t("sectionSystem") } as NavItem]
      : []),
  ];
  // entries of an optional module that is off are hidden (its routes answer 404)
  const items = allItems.filter((i) => !ADMIN_ITEM_MODULES[i.href] || moduleActive(ADMIN_ITEM_MODULES[i.href]));

  // The personal dashboard goes at the top of the sidebar (blogLink), not in the footer.
  // The footer keeps only theme and logout. The mobile top bar keeps its link.
  return (
    <div className="flex flex-1 flex-col">
      <div className="flex items-center justify-between border-b border-border px-5 py-3 text-sm lg:hidden">
        <Link href="/dashboard" className="text-muted hover:text-foreground">
          {tc("myDashboard")}
        </Link>
        <div className="flex items-center gap-3">
          <ThemeToggle />
          <Button variant="secondary" size="sm" onClick={() => logout().then(() => router.push("/login"))}>
            {tc("signOut")}
          </Button>
        </div>
      </div>
      <DashboardShell
        items={items}
        eyebrow={t("administration")}
        homeHref="/admin"
        platformLink={{ href: "/", label: t("backToPlatform") }}
        blogLink={{ href: "/dashboard", label: tc("myDashboard"), icon: "✎" }}
        footer={(collapsed) =>
          collapsed ? (
            <div className="flex flex-col items-center gap-2 px-1">
              <div className="flex flex-wrap justify-center gap-1">
                <ThemeToggle />
              </div>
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
              <Button variant="secondary" size="sm" onClick={() => logout().then(() => router.push("/login"))}>
                {tc("signOut")}
              </Button>
            </div>
          )
        }
      >
        {/* every admin page shares one centered body, as wide as the Spaces list */}
        <div className="mx-auto w-full max-w-6xl">{children}</div>
      </DashboardShell>
      <StepUpDialogHost />
    </div>
  );
}
