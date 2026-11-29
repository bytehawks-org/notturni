import { describe, expect, it } from "vitest";

import { needsPrimarySlug, soloRoute } from "@/lib/solo-routing";

describe("solo routing of the public map", () => {
  it("rewrites /mappa to the primary blog route", () => {
    expect(soloRoute("/mappa", "foo")).toEqual({ type: "rewrite", pathname: "/foo/mappa" });
    expect(needsPrimarySlug("/mappa")).toBe(true);
  });

  it("redirects the old /{primary}/mappa URL to the root", () => {
    expect(soloRoute("/foo/mappa", "foo")).toEqual({ type: "redirect", pathname: "/mappa" });
  });

  it("leaves a post or a space named mappa alone", () => {
    expect(soloRoute("/bar/mappa", "foo")).toEqual({ type: "none" });
    expect(soloRoute("/mappatura", "foo")).toEqual({ type: "none" });
  });
});
