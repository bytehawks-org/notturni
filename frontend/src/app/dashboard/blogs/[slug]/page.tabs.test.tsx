import { describe, expect, it } from "vitest";

import { visibleTabsFor } from "@/app/dashboard/blogs/[slug]/page";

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
});
