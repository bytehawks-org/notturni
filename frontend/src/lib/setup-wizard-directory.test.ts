import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";

import {
  DIRECTORY_DESCRIPTION_MAX,
  DIRECTORY_LANGUAGES_MAX,
  generateEnv,
  generateValues,
  PLATFORM_DEFAULTS,
  SOLO_DEFAULTS,
  type SetupAnswers,
} from "@/lib/setup-wizard";

const chart = parse(readFileSync(resolve(__dirname, "../../../helm/notturni/values.yaml"), "utf8")) as Record<string, unknown>;

const listed: SetupAnswers = {
  ...PLATFORM_DEFAULTS,
  directoryRegister: true,
  directoryDescription: '  Community: "notes", with a colon  ',
  directoryLanguages: " it, en ,, ",
};

const directoryEnvLines = (env: string) => env.split("\n").filter((l) => l.startsWith("NOCT_DIRECTORY_"));

describe("setup wizard: directory question", () => {
  it("solo has no directory question and emits no directory variables or values", () => {
    const solo = { ...SOLO_DEFAULTS, directoryRegister: true, directoryDescription: "x", directoryLanguages: "it" };
    expect(directoryEnvLines(generateEnv(solo))).toEqual([]);
    expect(generateValues(solo)).not.toContain("federation:");
  });

  it("platform default is off and says so explicitly in .env and values", () => {
    expect(directoryEnvLines(generateEnv(PLATFORM_DEFAULTS))).toEqual(["NOCT_DIRECTORY_REGISTER=false"]);
    const values = parse(generateValues(PLATFORM_DEFAULTS));
    expect(values.federation).toEqual({ directory: { register: false } });
  });

  it("platform on emits register, description and languages in both formats", () => {
    expect(directoryEnvLines(generateEnv(listed))).toEqual([
      "NOCT_DIRECTORY_REGISTER=true",
      'NOCT_DIRECTORY_DESCRIPTION=Community: "notes", with a colon',
      "NOCT_DIRECTORY_LANGUAGES=it,en",
    ]);
    const values = parse(generateValues(listed));
    expect(values.federation).toEqual({
      directory: { register: true, description: 'Community: "notes", with a colon', languages: "it,en" },
    });
  });

  it("omits empty description and languages when on", () => {
    const bare = { ...PLATFORM_DEFAULTS, directoryRegister: true };
    expect(directoryEnvLines(generateEnv(bare))).toEqual(["NOCT_DIRECTORY_REGISTER=true"]);
    expect(parse(generateValues(bare)).federation).toEqual({ directory: { register: true } });
  });

  it("drops description and languages when off", () => {
    const off = { ...listed, directoryRegister: false };
    expect(directoryEnvLines(generateEnv(off))).toEqual(["NOCT_DIRECTORY_REGISTER=false"]);
    expect(parse(generateValues(off)).federation).toEqual({ directory: { register: false } });
  });

  it("caps the description and the language list at the documented limits", () => {
    const long = {
      ...listed,
      directoryDescription: "d".repeat(DIRECTORY_DESCRIPTION_MAX + 50),
      directoryLanguages: Array.from({ length: DIRECTORY_LANGUAGES_MAX + 3 }, (_, i) => `l${i}`).join(","),
    };
    const env = directoryEnvLines(generateEnv(long));
    expect(env.find((l) => l.startsWith("NOCT_DIRECTORY_DESCRIPTION="))?.length).toBe(
      "NOCT_DIRECTORY_DESCRIPTION=".length + DIRECTORY_DESCRIPTION_MAX
    );
    expect(env.find((l) => l.startsWith("NOCT_DIRECTORY_LANGUAGES="))?.split(",")).toHaveLength(DIRECTORY_LANGUAGES_MAX);
  });

  it("emits only keys that exist in helm/notturni/values.yaml", () => {
    const out = parse(generateValues(listed));
    const check = (o: unknown, path: string[]): void => {
      if (!o || typeof o !== "object") return;
      for (const [k, v] of Object.entries(o)) {
        let cur: unknown = chart;
        for (const p of [...path, k]) cur = (cur as Record<string, unknown>)?.[p];
        expect(cur !== undefined, [...path, k].join(".")).toBe(true);
        check(v, [...path, k]);
      }
    };
    check(out.federation, ["federation"]);
  });
});
