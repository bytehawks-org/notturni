import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";

import { PublicPostView } from "@/components/blog/PublicPostView";
import { getPostPreview } from "@/lib/server-api";

type Params = { token: string };

/** Never indexed and never cached: the link is a short-lived permission (2 hours) to read a post that is not
 * public yet, and the token must not leak through the Referer of the links in the post. */
export async function generateMetadata({ params }: { params: Promise<Params> }): Promise<Metadata> {
  const { token } = await params;
  const [post, t] = await Promise.all([getPostPreview(token).catch(() => null), getTranslations("PostPreview")]);
  return {
    title: post ? `${t("title")} · ${post.title}` : t("title"),
    robots: { index: false, follow: false, nocache: true },
    referrer: "no-referrer",
  };
}

export const dynamic = "force-dynamic";

/** Preview of a post (draft, in review or scheduled) from the editor: the same page a reader will see, with a
 * bar that tells the status, and without comments, sharing, reports and read counts. */
export default async function PostPreviewPage({ params }: { params: Promise<Params> }) {
  const { token } = await params;
  return <PublicPostView params={Promise.resolve({ blogSlug: "", postSlug: "" })} previewToken={token} />;
}
