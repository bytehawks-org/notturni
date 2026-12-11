import { getTranslations } from "next-intl/server";

import type { GatedPost } from "@/lib/gated-post";
import { clientKey, createRateLimiter } from "@/lib/rate-limit";
import { renderPost } from "@/lib/markdown";
import type { Post } from "@/lib/types";

/** Reads a post of a `members` blog for a signed-in reader, or a password-protected post, and returns it rendered.
 *
 * A protected post is opened by a member of its Space (Bearer token) or by the token of
 * `POST /api/v1/posts/{id}/unlock`, sent in the `x-noct-post-unlock` header; the answer then says `locked: false`.
 * With only the unlock token there is no session check: the backend verifies the token's signature.
 *
 * `GET /api/gated-post?blog={slug}&post={slug}` with `Authorization: Bearer <access token>` (the token the browser
 * keeps in memory). The route forwards the token to the backend, which decides who may read; it never reads
 * cookies. Cache safety: the backend call is `no-store`, the answer is `private, no-store`, and the route is not
 * part of any cached page. The token is never logged. A token the backend does not accept as a session gets 401
 * before any rendering. Markdown is rendered with the same sanitizing renderer as the
 * public post page, so the browser can inject the HTML.
 */
export const dynamic = "force-dynamic";

const UNLOCK_HEADER = "x-noct-post-unlock";

const PRIVATE_NO_STORE = { "Cache-Control": "private, no-store", Vary: `Authorization, ${UNLOCK_HEADER}` };

/** Shape of an unlock token (`<uuid>.<expiry>.<hex signature>`): anything else is not forwarded. */
function isUnlockToken(value: string): boolean {
  return /^[0-9a-f-]{36}\.\d{1,12}\.[0-9a-f]{64}$/.test(value);
}

function backendUrl(): string {
  return process.env.NOCT_BACKEND_INTERNAL_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8000";
}

/** Slugs go into the backend path. Post slugs have no format rule, so reject only what changes the path: dot
 * segments (`.` and `..` are resolved by `fetch`), control characters and absurd lengths. */
function isSafeSlug(value: string): boolean {
  return value.length <= 200 && value !== "." && value !== ".." && !/[\u0000-\u001F\u007F]/.test(value);
}

function reply(body: unknown, status: number, extra: Record<string, string> = {}): Response {
  return Response.json(body, { status, headers: { ...PRIVATE_NO_STORE, ...extra } });
}

/** Per-IP guard: every call costs two backend requests and a Markdown render. 60 calls a minute covers a
 * reader opening posts; more is a scraper or a loop. Per replica (see `createRateLimiter`). */
const limiter = createRateLimiter({ limit: 60, windowMs: 60_000 });

export async function GET(request: Request): Promise<Response> {
  const wait = limiter.check(clientKey(request.headers));
  if (wait !== null) return reply({ code: "rate_limited" }, 429, { "Retry-After": String(wait) });
  const authorization = request.headers.get("authorization") ?? "";
  const hasBearer = /^Bearer \S+$/.test(authorization);
  const unlock = request.headers.get(UNLOCK_HEADER) ?? "";
  const hasUnlock = isUnlockToken(unlock);
  if (!hasBearer && !hasUnlock) return reply({ code: "unauthenticated" }, 401);

  const params = new URL(request.url).searchParams;
  const blog = params.get("blog");
  const post = params.get("post");
  if (!blog || !post || !isSafeSlug(blog) || !isSafeSlug(post)) return reply({ code: "bad_request" }, 400);

  // The backend treats an unknown token as anonymous, which can read public posts: without this check any
  // `Bearer x` would make the server render public posts uncached (CPU cost). Require a real session first.
  if (hasBearer) {
    try {
      const me = await fetch(`${backendUrl()}/api/v1/auth/me`, { headers: { Authorization: authorization }, cache: "no-store" });
      if (me.status === 401) return reply({ code: "unauthenticated" }, 401);
      if (!me.ok) return reply({ code: "unavailable" }, 502);
    } catch {
      return reply({ code: "unavailable" }, 502);
    }
  }

  let upstream: Response;
  try {
    const forwarded: Record<string, string> = {};
    if (hasBearer) forwarded.Authorization = authorization;
    if (hasUnlock) forwarded[UNLOCK_HEADER] = unlock;
    upstream = await fetch(`${backendUrl()}/api/v1/blogs/${encodeURIComponent(blog)}/posts/${encodeURIComponent(post)}`, {
      headers: forwarded,
      cache: "no-store",
    });
  } catch {
    return reply({ code: "unavailable" }, 502);
  }
  if (upstream.status === 401) return reply({ code: "unauthenticated" }, 401);
  if (upstream.status === 404) return reply({ code: "not_found" }, 404);
  if (!upstream.ok) return reply({ code: "unavailable" }, 502);

  const data = (await upstream.json()) as Post;
  // still locked (wrong or expired token, not a member): nothing to render. With only an unlock token, render
  // protected posts only: a made-up token must not turn the route into an uncached renderer of public posts.
  if (data.locked || (!hasBearer && !data.password_protected)) return reply({ code: "locked" }, 403);
  const t = await getTranslations("Post");
  const { html } = await renderPost(data.content, {
    mentions: data.mentions_enabled,
    tags: data.tags,
    notes: data.notes,
    footnoteLabels: { title: t("notes"), backToText: t("backToText") },
    expandImageLabel: t("expandImage"),
    copyCodeLabel: t("copyCode"),
    copiedCodeLabel: t("copiedCode"),
    snippets: data.snippets,
  });
  const body: GatedPost = {
    id: data.id,
    title: data.title,
    subtitle: data.subtitle ?? null,
    author_display_name: data.author_display_name,
    published_at: data.published_at,
    html,
  };
  return reply(body, 200);
}
