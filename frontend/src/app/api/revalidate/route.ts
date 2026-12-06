import { timingSafeEqual } from "node:crypto";

import { revalidateTag } from "next/cache";

/** On-demand invalidation of the cache of public Server Components.
 *
 * The backend calls it (fire-and-forget) after a change to public content.
 * See `crates/noct-core/src/revalidate.rs`. It is protected by a shared secret
 * (`NOCT_REVALIDATE_SECRET`, identical in both services). If the secret is not
 * configured, the endpoint does not exist, and the cache relies only on the time window
 * (`REVALIDATE_SECONDS` in `src/lib/revalidate.ts`).
 *
 * Body: `{ "tags": ["blog:il-mio-blog", "feed", ...] }`. The tag strings
 * are the ones produced by `revalidateTags` in `src/lib/revalidate.ts`.
 */

const MAX_TAGS = 50;
const MAX_TAG_LENGTH = 256; // Limit of revalidateTag

function secretMatches(provided: string, expected: string): boolean {
  const a = Buffer.from(provided);
  const b = Buffer.from(expected);
  // timingSafeEqual requires buffers of equal length. The length check
  // is not constant-time, but it does not reveal the secret, only its length.
  return a.length === b.length && timingSafeEqual(a, b);
}

export async function POST(request: Request): Promise<Response> {
  const expected = process.env.NOCT_REVALIDATE_SECRET;
  if (!expected) {
    // Feature not configured: do not advertise it
    return new Response("Not found", { status: 404 });
  }

  const auth = request.headers.get("authorization") ?? "";
  const provided = auth.startsWith("Bearer ") ? auth.slice(7) : "";
  if (!provided || !secretMatches(provided, expected)) {
    return new Response("Unauthorized", { status: 401 });
  }

  let body: unknown;
  try {
    body = await request.json();
  } catch {
    return Response.json({ error: "Body JSON non valido." }, { status: 400 });
  }

  const rawTags = (body as { tags?: unknown })?.tags;
  if (!Array.isArray(rawTags)) {
    return Response.json({ error: "Campo `tags` mancante o non è un array." }, { status: 400 });
  }

  const tags = Array.from(
    new Set(
      rawTags.filter(
        (t): t is string => typeof t === "string" && t.length > 0 && t.length <= MAX_TAG_LENGTH
      )
    )
  ).slice(0, MAX_TAGS);

  for (const tag of tags) {
    // `expire: 0`: immediate expiry, the next request regenerates the page (Next docs for external
    // webhooks). With "max" (stale-while-revalidate), a post just unpublished or
    // deleted stayed visible: the backend returns 404 and the fetch did not replace the cached copy.
    revalidateTag(tag, { expire: 0 });
  }

  return Response.json({ revalidated: tags });
}
