import { describe, expect, it } from "vitest";

import { visibleGroupsFor, visibleTabsFor } from "@/app/dashboard/blogs/[slug]/page";

const all = () => true;

describe("Space dashboard tabs", () => {
  it("shows every tab to the owner when all the modules are on", () => {
    const tabs = visibleTabsFor(true, null, true, all);
    expect(tabs[0]).toBe("overview");
    expect(tabs).toEqual(expect.arrayContaining(["newsletter", "comments", "layout", "fields", "snippets", "import", "export", "git"]));
  });

  it("hides the tabs of the optional modules that are off", () => {
    const off = ["newsletter", "comments", "snippets", "git_sync", "custom_fields"];
    const tabs = visibleTabsFor(true, null, true, (m) => !off.includes(m));
    for (const tab of ["newsletter", "comments", "snippets", "git", "fields"]) expect(tabs).not.toContain(tab);
    expect(tabs).toEqual(expect.arrayContaining(["posts", "media", "settings", "collaborators"]));
  });

  it("starts from the posts when discovery (the overview) is off", () => {
    expect(visibleTabsFor(false, "autore", false, (m) => m !== "discovery")[0]).toBe("posts");
  });

  it("hides the static pages until the Space switches them on", () => {
    expect(visibleTabsFor(true, null, false, all, false)).not.toContain("pages");
    expect(visibleTabsFor(true, null, false, all, true)).toContain("pages");
  });

  it("groups contents, appearance and backup under one menu entry each", () => {
    const groups = visibleGroupsFor(visibleTabsFor(true, null, true, all, true));
    const byId = Object.fromEntries(groups.map((g) => [g.id, g.tabs]));
    expect(byId.contents).toEqual(["posts", "outline", "pages"]);
    expect(byId.look).toEqual(["appearance", "layout"]);
    expect(byId.backup).toEqual(["import", "export", "git"]);
    expect(groups.map((g) => g.id)).not.toContain("import");
  });

  it("drops a group when none of its tabs is visible", () => {
    const off = ["import", "export", "git_sync"];
    const groups = visibleGroupsFor(visibleTabsFor(true, null, true, (m) => !off.includes(m)));
    expect(groups.map((g) => g.id)).not.toContain("backup");
    expect(visibleGroupsFor(visibleTabsFor(false, "autore", false, all, false)).find((g) => g.id === "contents")?.tabs).toEqual(["posts"]);
  });
});
