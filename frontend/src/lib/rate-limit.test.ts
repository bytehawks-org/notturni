import { describe, expect, it } from "vitest";

import { clientKey, createRateLimiter } from "@/lib/rate-limit";

describe("createRateLimiter", () => {
  it("allows up to the limit in a window, then asks to wait until the window ends", () => {
    const rl = createRateLimiter({ limit: 2, windowMs: 60_000 });
    expect(rl.check("a", 0)).toBeNull();
    expect(rl.check("a", 1_000)).toBeNull();
    expect(rl.check("a", 30_000)).toBe(30);
    expect(rl.check("b", 30_000)).toBeNull();
    expect(rl.check("a", 60_000)).toBeNull();
  });

  it("keeps the map bounded", () => {
    const rl = createRateLimiter({ limit: 1, windowMs: 60_000, maxKeys: 2 });
    rl.check("a", 0);
    rl.check("b", 0);
    rl.check("c", 0);
    // "a" was evicted: it starts a fresh window
    expect(rl.check("a", 1)).toBeNull();
  });
});

describe("clientKey", () => {
  it("takes the address written by the ingress, not the client-supplied ones", () => {
    expect(clientKey(new Headers({ "x-forwarded-for": "6.6.6.6, 203.0.113.9" }))).toBe("203.0.113.9");
    expect(clientKey(new Headers({ "x-real-ip": "198.51.100.1" }))).toBe("198.51.100.1");
    expect(clientKey(new Headers())).toBe("unknown");
  });
});
