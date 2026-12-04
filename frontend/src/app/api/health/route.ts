/** Health check del frontend.
 *
 * `GET /api/health` è la sonda di liveness: risponde 200 senza chiamare il backend, così un guasto
 * del backend non fa riavviare il frontend. `GET /api/health?deep=1` controlla anche il backend
 * (`/api/v1/health`, timeout 2 s) e risponde 503 se non è raggiungibile.
 *
 * Il corpo è volutamente minimo: nessuna versione, nessun host o URL interno, così la rotta può
 * restare pubblica. Il backend è letto dalle stesse variabili del proxy (`NOCT_BACKEND_INTERNAL_URL`).
 */

const BACKEND_TIMEOUT_MS = 2_000;

const NO_STORE = { "Cache-Control": "no-store" };

function backendUrl(): string {
  return process.env.NOCT_BACKEND_INTERNAL_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8000";
}

/** `true` se il backend risponde 2xx entro il timeout. Ogni errore (rete, timeout, 5xx) è `false`. */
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
