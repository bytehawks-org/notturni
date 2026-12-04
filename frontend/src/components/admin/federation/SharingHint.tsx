"use client";

import Link from "next/link";
import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";

import { Alert } from "@/components/ui/Alert";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { usePrimaryBlogSlug } from "@/lib/primary-blog-client";

/** Points the owner of a solo instance to the sharing control while the primary space is not shared. Sharing is
 * always an explicit choice. Renders nothing while the state is unknown, also after an error (for example 403 for a
 * super admin who does not own the space). */
export function SharingHint() {
  const t = useTranslations("AdminFederation.sharingHint");
  const { authFetch } = useAuth();
  const slug = usePrimaryBlogSlug();
  const [notShared, setNotShared] = useState(false);

  useEffect(() => {
    if (!slug) return;
    let active = true;
    authFetch((token) => api.federation.spaceSharing(token, slug))
      .then((sharing) => active && setNotShared(!sharing.shared))
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [authFetch, slug]);

  if (!slug || !notShared) return null;
  return (
    <Alert kind="info">
      {t("text")}{" "}
      <Link href={`/dashboard/blogs/${encodeURIComponent(slug)}?tab=settings#settings-federation`} className="underline">
        {t("link")}
      </Link>
    </Alert>
  );
}
