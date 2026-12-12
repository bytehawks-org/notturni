"use client";

import { useLocale, useTranslations } from "next-intl";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";

import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { formatDate } from "@/lib/format";
import type { GatedPost } from "@/lib/gated-post";
import { WikiIndex } from "@/components/space/WikiIndex";
import { canSignUp } from "@/lib/access-required";
import type { Blog, OutlineNode, Post } from "@/lib/types";
import { articlesOf } from "@/lib/space-mode";

export type AccessGateProps =
  | { kind: "post"; blogSlug: string; postSlug: string; basePath: string }
  | { kind: "blog"; blogSlug: string; basePath: string }
  /** `/{slug}/wiki` of a blog with its integrated wiki. */
  | { kind: "wiki"; blogSlug: string; basePath: string };

/** Reads a gated post through the server route. The browser sends the in-memory access token. The route renders
 * the Markdown and answers `private, no-store`. A non-2xx answer becomes an `ApiClientError`, so `authFetch`
 * can refresh the token once on a 401. */
async function fetchGatedPost(token: string, blogSlug: string, postSlug: string): Promise<GatedPost> {
  const res = await fetch(`/api/gated-post?${new URLSearchParams({ blog: blogSlug, post: postSlug })}`, {
    headers: { Authorization: `Bearer ${token}` },
    cache: "no-store",
  });
  if (!res.ok) throw new ApiClientError(res.status, "Contenuto non disponibile.");
  return (await res.json()) as GatedPost;
}

type Loaded =
  | { kind: "post"; post: GatedPost }
  | { kind: "blog"; blog: Blog; posts: Post[] }
  | { kind: "wiki"; blog: Blog; outline: OutlineNode[] };

/** Stands in for content that exists but needs a signed-in reader (`401 access_required`, `requires: login`).
 * The server HTML carries no content. While the session is restored, nothing is shown. An anonymous visitor
 * gets a page that says the content is for members only, with a sign-in link and, when the instance accepts
 * new accounts (`canSignUp`), a sign-up link. A signed-in visitor gets the content loaded from the browser. */
export function AccessGate(props: AccessGateProps) {
  const t = useTranslations("AccessGate");
  const locale = useLocale();
  const pathname = usePathname();
  const { user, loading, authFetch } = useAuth();
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [failed, setFailed] = useState(false);
  const [signUp, setSignUp] = useState(false);
  const { kind, blogSlug } = props;
  const postSlug = props.kind === "post" ? props.postSlug : null;

  // anonymous visitor: offer the sign-up only where the instance accepts new accounts
  useEffect(() => {
    if (loading || user) return;
    let cancelled = false;
    api.config
      .get()
      .then((config) => {
        if (!cancelled) setSignUp(canSignUp(config));
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [loading, user]);

  useEffect(() => {
    if (loading || !user) return;
    let cancelled = false;
    const load: Promise<Loaded> =
      kind === "post" && postSlug
        ? authFetch((token) => fetchGatedPost(token, blogSlug, postSlug)).then((post) => ({ kind: "post", post }))
        : kind === "wiki"
          ? authFetch((token) => Promise.all([api.blogs.get(blogSlug, token), api.wiki.outline(token, blogSlug)])).then(
              ([blog, outline]) => ({ kind: "wiki", blog, outline }),
            )
          : authFetch((token) => Promise.all([api.blogs.get(blogSlug, token), api.posts.list(token, blogSlug)])).then(
            ([blog, posts]) => ({ kind: "blog", blog, posts: articlesOf(blog, posts) }),
          );
    load
      .then((result) => {
        if (!cancelled) setLoaded(result);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [loading, user, authFetch, kind, blogSlug, postSlug]);

  const shell = "mx-auto w-full max-w-[680px] flex-1 px-5 py-16";

  if (loading) return <main className={shell} aria-busy="true" />;

  if (!user) {
    return (
      <main className={shell}>
        <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground">{t("title")}</h1>
        <p className="mt-4 text-[15px] leading-relaxed text-foreground/80">{t("loginNotice")}</p>
        <div className="mt-6 flex flex-wrap items-center gap-3">
          <Link
            href={`/login?next=${encodeURIComponent(pathname)}`}
            className="inline-block rounded-lg bg-primary px-4 py-2 text-sm font-medium text-background no-underline"
          >
            {t("signIn")}
          </Link>
          {signUp && (
            <Link
              href="/register"
              className="inline-block rounded-lg border border-border px-4 py-2 text-sm font-medium text-foreground no-underline hover:border-primary/50"
            >
              {t("signUp")}
            </Link>
          )}
        </div>
        {signUp && <p className="mt-3 text-sm text-muted">{t("signUpNotice")}</p>}
      </main>
    );
  }

  if (failed) {
    return (
      <main className={shell}>
        <p role="alert" className="text-[15px] text-muted">
          {t("loadError")}
        </p>
      </main>
    );
  }

  if (!loaded) return <main className={shell} aria-busy="true" />;

  if (loaded.kind === "post") {
    const { post } = loaded;
    return (
      <main className={shell}>
        <article>
          <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[44px]">
            {post.title}
          </h1>
          {post.subtitle ? (
            <p className="mt-2 font-serif text-[24px] italic leading-snug text-muted md:text-[30px]">{post.subtitle}</p>
          ) : null}
          <p className="mt-3 text-sm text-muted">
            {t("author", { name: post.author_display_name })}
            {post.published_at ? ` · ${formatDate(post.published_at, locale)}` : ""}
          </p>
          {/* sanitized on the server by `renderPost` (DOMPurify) */}
          <div
            className="notturni-prose notturni-prose--reading mt-8 leading-[1.7]"
            dangerouslySetInnerHTML={{ __html: post.html }}
          />
        </article>
      </main>
    );
  }

  if (loaded.kind === "wiki") {
    return (
      <main className={shell}>
        <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[44px]">
          {loaded.blog.title} · Wiki
        </h1>
        <WikiIndex outline={loaded.outline} basePath={props.basePath} emptyLabel={t("noPages")} />
      </main>
    );
  }

  return (
    <main className={shell}>
      <h1 className="font-serif text-[34px] font-medium leading-[1.12] tracking-tight text-foreground md:text-[44px]">
        {loaded.blog.title}
      </h1>
      <h2 className="mt-8 font-mono text-[11px] uppercase tracking-[.08em] text-muted">{t("postsHeading")}</h2>
      {loaded.posts.length === 0 ? (
        <p className="py-6 text-sm text-muted">{t("noPosts")}</p>
      ) : (
        <ul className="mt-3 flex flex-col gap-2">
          {loaded.posts.map((p) => (
            <li key={p.id}>
              <Link href={`${props.basePath}/${p.slug}`} className="text-primary no-underline hover:underline">
                {p.title}
              </Link>
            </li>
          ))}
        </ul>
      )}
    </main>
  );
}
