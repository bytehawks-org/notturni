import { describe, expect, it } from "vitest";

import { AccessRequiredError, canSignUp, safeNextPath, throwIfAccessRequired } from "@/lib/access-required";

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });

describe("throwIfAccessRequired", () => {
  it("throws on 401 with code access_required", async () => {
    const res = json(401, { detail: "Accesso richiesto.", code: "access_required", requires: "login" });
    const error = await throwIfAccessRequired(res).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(AccessRequiredError);
    expect((error as AccessRequiredError).requires).toBe("login");
  });

  it("leaves the body readable for the caller", async () => {
    const res = json(401, { code: "access_required" });
    await throwIfAccessRequired(res).catch(() => undefined);
    expect(await res.json()).toEqual({ code: "access_required" });
  });

  it.each([
    ["another 401", json(401, { detail: "Non autenticato." })],
    ["a 401 without a JSON body", new Response("nope", { status: 401 })],
    ["a 404", json(404, { code: "access_required" })],
    ["a 200", json(200, [])],
  ])("does not throw on %s", async (_name, res) => {
    await expect(throwIfAccessRequired(res)).resolves.toBeUndefined();
  });
});

describe("safeNextPath", () => {
  it.each(["/blog/post", "/", "/blog?x=1"])("accepts %s", (value) => {
    expect(safeNextPath(value)).toBe(value);
  });

  it.each([null, undefined, "", "blog", "//evil.example.com", "https://evil.example.com", "/\\evil.example.com", "/\t/evil.example.com", "/\n/evil.example.com", "/\r/evil.example.com", "/\u0000x"])(
    "rejects %s",
    (value) => {
      expect(safeNextPath(value)).toBeNull();
    },
  );
});

describe("canSignUp", () => {
  it("follows the registration mode in platform and reader sign-up in solo", () => {
    expect(canSignUp({ deployment_mode: "platform", registration_mode: "open" })).toBe(true);
    expect(canSignUp({ deployment_mode: "platform", registration_mode: "invite" })).toBe(false);
    expect(canSignUp({ deployment_mode: "solo", registration_mode: "open" })).toBe(false);
    expect(canSignUp({ deployment_mode: "solo", registration_mode: "closed", reader_signup_enabled: true })).toBe(true);
  });
});
