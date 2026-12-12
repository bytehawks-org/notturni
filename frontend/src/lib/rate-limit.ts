/** In-process fixed-window rate limiter for the frontend route handlers.
 *
 * Each Next.js replica counts on its own: with N replicas a client gets up to N times the limit. That is
 * acceptable for a cost guard (the backend keeps its own limits); it is not an abuse control across replicas.
 * The map is bounded: when it is full, expired windows are dropped first, then the oldest entries. */
export interface RateLimiter {
  /** `null` when the call is allowed, otherwise the seconds to wait. */
  check(key: string, now?: number): number | null;
}

export function createRateLimiter({ limit, windowMs, maxKeys = 10_000 }: { limit: number; windowMs: number; maxKeys?: number }): RateLimiter {
  const windows = new Map<string, { start: number; count: number }>();
  return {
    check(key, now = Date.now()) {
      let w = windows.get(key);
      if (!w || now - w.start >= windowMs) {
        if (!w && windows.size >= maxKeys) {
          for (const [k, v] of windows) if (now - v.start >= windowMs) windows.delete(k);
          while (windows.size >= maxKeys) windows.delete(windows.keys().next().value as string);
        }
        w = { start: now, count: 0 };
        windows.delete(key);
        windows.set(key, w);
      }
      w.count += 1;
      if (w.count <= limit) return null;
      return Math.max(1, Math.ceil((w.start + windowMs - now) / 1000));
    },
  };
}

/** Client address for a rate-limit key: the last `X-Forwarded-For` value (written by the ingress in front of
 * the frontend; values on the left are client input), else `X-Real-IP`, else a shared bucket. */
export function clientKey(headers: Headers): string {
  const xff = headers.get("x-forwarded-for");
  const last = xff?.split(",").map((s) => s.trim()).filter(Boolean).pop();
  return last || headers.get("x-real-ip")?.trim() || "unknown";
}
