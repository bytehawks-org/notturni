/** Frontend health check.
 *
 * `GET /api/health` is the liveness probe. It returns 200 without calling the backend, so a backend
 * failure does not restart the frontend. `GET /api/health?deep=1` also checks the backend
 * (`/api/v1/health`, 2 s timeout) and returns 503 if it is not reachable.
 *
 * The body is intentionally minimal: no version, no host or internal URL, so the route can
 * stay public. The backend is read from the same variables as the proxy (`NOCT_BACKEND_INTERNAL_URL`).
 */

const BACKEND_TIMEOUT_MS = 2_000;

const NO_STORE = { "Cache-Control": "no-store" };

function backendUrl(): string {
  return process.env.NOCT_BACKEND_INTERNAL_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8000";
}

/** `true` if the backend responds with 2xx within the timeout. Any error (network, timeout, 5xx) is `false`. */
async function backendIsHealthy(): Promise<boolean> {
  try {
    const res = await fetch(`${backendUrl()}/api/v1/health`, {
      cache: "no-store",
      signal: AbortSignal.timeout(BACKEND_TIMEOUT_MS),
    });
    return res.ok;
  } catch {
    return false;
  }
}

export async function GET(request: Request): Promise<Response> {
  const deep = new URL(request.url).searchParams.get("deep") === "1";
  if (!deep) {
    return Response.json({ status: "ok" }, { status: 200, headers: NO_STORE });
  }
  if (await backendIsHealthy()) {
    return Response.json({ status: "ok" }, { status: 200, headers: NO_STORE });
  }
  return Response.json({ status: "unavailable" }, { status: 503, headers: NO_STORE });
}
