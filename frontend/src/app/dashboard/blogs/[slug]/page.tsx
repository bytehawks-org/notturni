"use client";

import { useTranslations } from "next-intl";
import Link from "next/link";
import { useParams, useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useState } from "react";

import { useSiteFlags } from "@/components/SiteConfigProvider";
import { VisibilityLabel } from "@/components/blog/VisibilityBand";
import { AppearanceTab } from "@/components/dashboard/blog/AppearanceTab";
import { CollaboratorsTab } from "@/components/dashboard/blog/CollaboratorsTab";
import { CommentsTab } from "@/components/dashboard/blog/CommentsTab";
import { CustomFieldsTab } from "@/components/dashboard/blog/CustomFieldsTab";
import { SnippetsTab } from "@/components/dashboard/blog/SnippetsTab";
import { LayoutTab } from "@/components/dashboard/blog/LayoutTab";
import { effectiveDisplayMode } from "@/lib/space-mode";
import { ExportTab } from "@/components/dashboard/blog/ExportTab";
import { GitSyncTab } from "@/components/dashboard/blog/GitSyncTab";
import { ImportTab } from "@/components/dashboard/blog/ImportTab";
import { MediaTab } from "@/components/dashboard/blog/MediaTab";
import { NewsletterTab } from "@/components/dashboard/blog/NewsletterTab";
import { NotesTab } from "@/components/dashboard/blog/NotesTab";
import { MyMembershipCard } from "@/components/dashboard/blog/MyMembershipCard";
import { OutlineTab } from "@/components/dashboard/blog/OutlineTab";
import { OverviewTab } from "@/components/dashboard/blog/OverviewTab";
import { PagesTab } from "@/components/dashboard/blog/PagesTab";
import { PostsTab } from "@/components/dashboard/blog/PostsTab";
import { PublicationsTab } from "@/components/dashboard/blog/PublicationsTab";
import { SettingsTab } from "@/components/dashboard/blog/SettingsTab";
import { errorMessage, roleMessageKey } from "@/components/dashboard/blog/shared";
import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { SkeletonRows } from "@/components/ui/States";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { usePrimaryBlogSlug } from "@/lib/primary-blog-client";
import { useModules } from "@/components/SiteConfigProvider";
import { blogAddress, isPrimaryBlog, siteHost, spaceHref } from "@/lib/site";
import { type Blog, type BlogRole } from "@/lib/types";

type Tab = "overview" | "posts" | "outline" | "pages" | "publications" | "notes" | "media" | "newsletter" | "comments" | "appearance" | "layout" | "fields" | "snippets" | "import" | "export" | "git" | "collaborators" | "settings";
const TABS: Tab[] = ["overview", "posts", "outline", "pages", "publications", "notes", "media", "newsletter", "comments", "appearance", "layout", "fields", "snippets", "import", "export", "git", "collaborators", "settings"];

/** Tabs that belong to an optional module: hidden when the module is off (its routes answer 404). */
const TAB_MODULES: Partial<Record<Tab, string>> = {
  overview: "discovery",
  outline: "wiki",
  pages: "pages",
  publications: "publications",
  notes: "notes",
  newsletter: "newsletter",
  comments: "comments",
  layout: "layouts",
  fields: "custom_fields",
  snippets: "snippets",
  import: "import",
  export: "export",
  git: "git_sync",
};

/** Tabs visible per role. They mirror the real capabilities
 * of the backend (`crates/noct-core/src/authz.rs`:
 * WRITE_ROLES/MODERATE_ROLES/REVIEW_ROLES), not only owner/non-owner as before.
 * "Panoramica" is always visible to a user with a membership (users without one do not reach the page). */
function tabsForRole(isOwner: boolean, role: BlogRole | null): Tab[] {
  if (isOwner) return TABS;
  const isWriter = role === "autore" || role === "co_autore";
  const isReviewer = role === "revisore";
  const isModerator = role === "mediatore";
  const tabs: Tab[] = ["overview"];
  if (isWriter || isReviewer) tabs.push("posts", "outline");
  if (isWriter) tabs.push("pages", "publications", "notes", "media", "newsletter", "snippets");
  if (isModerator) tabs.push("comments");
  return tabs;
}

/** Tabs shown: those of the role, without the outline when the wiki is off for the Space, without the static pages
 * until the Space switches them on in its settings, and without the tabs of the optional modules that are off. */
export function visibleTabsFor(
  isOwner: boolean,
  role: BlogRole | null,
  wikiEnabled: boolean,
  moduleActive: (name: string) => boolean,
  staticPagesEnabled = true,
): Tab[] {
  return tabsForRole(isOwner, role)
    .filter((id) => id !== "outline" || wikiEnabled)
    .filter((id) => id !== "pages" || staticPagesEnabled)
    .filter((id) => !TAB_MODULES[id] || moduleActive(TAB_MODULES[id]!));
}

/** Menu entries: a group collects several tabs under one entry, with a second row for its tabs. The tab ids stay
 * the `?tab=` values, so links to a tab keep working. */
type TabGroup = { id: string; tabs: Tab[] };
const TAB_GROUPS: TabGroup[] = [
  { id: "overview", tabs: ["overview"] },
  { id: "contents", tabs: ["posts", "outline", "pages"] },
  { id: "publications", tabs: ["publications"] },
  { id: "notes", tabs: ["notes"] },
  { id: "media", tabs: ["media"] },
  { id: "newsletter", tabs: ["newsletter"] },
  { id: "comments", tabs: ["comments"] },
  { id: "look", tabs: ["appearance", "layout"] },
  { id: "fields", tabs: ["fields"] },
  { id: "snippets", tabs: ["snippets"] },
  { id: "backup", tabs: ["import", "export", "git"] },
  { id: "collaborators", tabs: ["collaborators"] },
  { id: "settings", tabs: ["settings"] },
];

/** Menu groups with at least one visible tab, each with its visible tabs only. */
export function visibleGroupsFor(visibleTabs: Tab[]): TabGroup[] {
  return TAB_GROUPS.map((g) => ({ id: g.id, tabs: g.tabs.filter((tab) => visibleTabs.includes(tab)) })).filter((g) => g.tabs.length > 0);
}

/** Groups with a label of their own; the others take the label of their only tab. */
const GROUP_LABELS: Record<string, string> = { contents: "groupContents", look: "groupLook", backup: "groupBackup" };

/** Blog card in the dashboard (mockup 5a-5c/2e/5g): header with
 * visibility and role, actions "Vedi il blog"/"Scrivi un post", tabs
 * that scroll on mobile. The active tab is in the URL (`?tab=`), so other
 * screens can link to it. The "Panoramica" tab uses `GET /blogs/{slug}/overview`. */
export default function BlogDetailPage() {
  const params = useParams<{ slug: string }>();
  const slug = params.slug;
  const router = useRouter();
  const searchParams = useSearchParams();
  const { user, accessToken, authFetch } = useAuth();
  const primarySlug = usePrimaryBlogSlug();
  const t = useTranslations("BlogTabs");
  const moduleActive = useModules();
  const { isSolo } = useSiteFlags();
  const ta = useTranslations("BlogAdmin");
  const tc = useTranslations("Common");

  const [blog, setBlog] = useState<Blog | null>(null);
  const [role, setRole] = useState<BlogRole | null>(null);
  const [memberOfLoaded, setMemberOfLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const tabParam = searchParams.get("tab");

  const load = useCallback(() => {
    api.blogs
      .get(slug, accessToken)
      .then(setBlog)
      .catch((err) => setError(errorMessage(err, tc("unexpectedError"))));
  }, [slug, accessToken, tc]);

  useEffect(load, [load]);

  useEffect(() => {
    if (!blog || !user || blog.owner_id === user.id) return;
    authFetch((token) => api.blogs.memberOf(token))
      .then((list) => setRole(list.find((m) => m.blog.slug === blog.slug)?.role ?? null))
      .catch(() => setRole(null))
      .finally(() => setMemberOfLoaded(true));
  }, [blog, user, authFetch]);

  if (error) return <Alert kind="error">{error}</Alert>;
  if (!blog || !user) return <SkeletonRows rows={5} />;

  const isOwner = blog.owner_id === user.id;
  if (!isOwner && !memberOfLoaded) return <SkeletonRows rows={5} />;
  const isWriter = isOwner || role === "autore" || role === "co_autore";
  const isModerator = isOwner || role === "mediatore";
  // The index exists only in wiki and docs spaces
  const visibleTabs = visibleTabsFor(isOwner, role, blog.wiki_enabled, moduleActive, blog.static_pages_enabled);
  const groups = visibleGroupsFor(visibleTabs);
  // first visible tab: "overview", unless its module (discovery) is off
  const defaultTab: Tab = visibleTabs[0] ?? "overview";
  const tab: Tab = visibleTabs.includes(tabParam as Tab) ? (tabParam as Tab) : defaultTab;
  const setTab = (next: Tab) => router.replace(`/dashboard/blogs/${slug}${next === defaultTab ? "" : `?tab=${next}`}`);
  const activeGroup = groups.find((g) => g.tabs.includes(tab));
  const groupLabel = (g: TabGroup) => (GROUP_LABELS[g.id] ? t(GROUP_LABELS[g.id]) : t(g.tabs[0]));
  // inside a group the appearance tab is the theme: "Aspetto" is the name of the group
  const subLabel = (id: Tab) => (id === "appearance" ? t("appearanceTheme") : t(id));

  return (
    <div className="mx-auto flex max-w-5xl flex-col gap-6">
      <div className="flex flex-col gap-4 md:flex-row md:items-start md:justify-between">
        <div className="flex min-w-0 flex-col gap-1.5">
          <Link href="/dashboard" className="text-[13px] text-muted no-underline hover:text-foreground">
            {tc("myDashboard")}
          </Link>
          <h1 className="truncate font-serif text-[28px] font-medium leading-tight text-foreground">{blog.title}</h1>
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[13px] text-muted">
            <span className="font-mono">
              {isPrimaryBlog(blog.slug, primarySlug) ? siteHost() : blogAddress(blog.slug)}
            </span>
            <VisibilityLabel visibility={blog.visibility} />
            {blog.deleted_at && <span className="font-semibold text-danger">{ta("deleted")}</span>}
            {blog.is_paused && !blog.deleted_at && <span className="font-semibold text-[#b8862b]">{ta("paused")}</span>}
            {blog.is_suspended && <span className="font-semibold text-danger">{ta("suspended")}</span>}
            {!isSolo && isOwner && <span>{ta("youAre", { role: ta("roles.owner") })}</span>}
            {!isSolo && !isOwner && role && <span>{ta("youAre", { role: ta(`roles.${roleMessageKey(role)}`) })}</span>}
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          <Link href={spaceHref(blog.slug, "", primarySlug)}>
            <Button variant="secondary" size="sm">
              {ta("viewBlog")}
            </Button>
          </Link>
          {isWriter && (
            <Link href={`/dashboard/blogs/${blog.slug}/posts/new`}>
              <Button size="sm">{ta("writePost")}</Button>
            </Link>
          )}
        </div>
      </div>

      {!isOwner && (
        <>
          <Alert kind="info">{ta("notOwner")}</Alert>
          <MyMembershipCard blogSlug={blog.slug} />
        </>
      )}

      <div className="flex flex-col gap-3">
        <div className="-mx-5 flex gap-1 overflow-x-auto border-b border-border px-5 lg:mx-0 lg:px-0">
          {groups.map((g) => (
            <button
              key={g.id}
              type="button"
              onClick={() => setTab(g.tabs[0])}
              aria-current={activeGroup?.id === g.id ? "page" : undefined}
              className={`whitespace-nowrap border-b-2 px-3.5 py-2 text-sm transition ${
                activeGroup?.id === g.id ? "border-primary font-medium text-foreground" : "border-transparent text-muted hover:text-foreground"
              }`}
            >
              {groupLabel(g)}
            </button>
          ))}
        </div>
        {activeGroup && activeGroup.tabs.length > 1 && (
          <div className="flex flex-wrap gap-2" role="tablist" aria-label={groupLabel(activeGroup)}>
            {activeGroup.tabs.map((id) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={tab === id}
                onClick={() => setTab(id)}
                className={`rounded-full border px-3 py-1 text-[13px] transition ${
                  tab === id ? "border-foreground bg-foreground text-background" : "border-border text-muted hover:text-foreground"
                }`}
              >
                {subLabel(id)}
              </button>
            ))}
          </div>
        )}
      </div>

      {tab === "overview" && <OverviewTab blogSlug={blog.slug} />}
      {tab === "posts" && <PostsTab blogSlug={blog.slug} canWrite={isWriter} />}
      {tab === "outline" && <OutlineTab blogSlug={blog.slug} canWrite={isWriter} versioned={blog.kind !== "blog"} />}
      {tab === "pages" && <PagesTab blog={blog} canWrite={isWriter} />}
      {tab === "publications" && <PublicationsTab blogSlug={blog.slug} canWrite={isWriter} />}
      {tab === "notes" && <NotesTab blogSlug={blog.slug} canWrite={isWriter} />}
      {tab === "media" && <MediaTab blogSlug={blog.slug} canWrite={isWriter} />}
      {tab === "newsletter" && isWriter && (
        <NewsletterTab
          blogSlug={blog.slug}
          isOwner={isOwner}
          initialSettings={{
            newsletter_auto_notify_enabled: blog.newsletter_auto_notify_enabled,
            newsletter_sender_name: blog.newsletter_sender_name,
            newsletter_banner_url: blog.newsletter_banner_url,
            newsletter_banner_alt_text: blog.newsletter_banner_alt_text,
          }}
        />
      )}
      {tab === "comments" && <CommentsTab blog={blog} canModerate={isModerator} onBlogUpdated={setBlog} />}
      {tab === "appearance" && isOwner && <AppearanceTab blogSlug={blog.slug} canEdit={isOwner} />}
      {tab === "fields" && isOwner && <CustomFieldsTab blogSlug={blog.slug} />}
      {tab === "layout" && isOwner && (
        <LayoutTab blogSlug={blog.slug} viewHref={spaceHref(blog.slug, "", primarySlug)} feedMode={effectiveDisplayMode(blog) === "feed"} />
      )}
      {tab === "snippets" && <SnippetsTab blogSlug={blog.slug} isOwner={isOwner} />}
      {tab === "import" && isOwner && <ImportTab blogSlug={blog.slug} />}
      {tab === "export" && isOwner && <ExportTab blogSlug={blog.slug} />}
      {tab === "git" && isOwner && <GitSyncTab blogSlug={blog.slug} />}
      {tab === "collaborators" && isOwner && <CollaboratorsTab blogSlug={blog.slug} />}
      {tab === "settings" && isOwner && <SettingsTab blog={blog} canEdit={isOwner} onUpdated={setBlog} />}
    </div>
  );
}
