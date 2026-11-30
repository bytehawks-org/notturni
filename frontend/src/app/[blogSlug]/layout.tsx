import type { Metadata } from "next";
import type { ReactNode } from "react";

import { spaceIcons, spaceTitleOf } from "@/lib/metadata";
import { getPublicBlog } from "@/lib/server-api";

interface PageParams {
  blogSlug: string;
}

/** Metadata comuni a tutte le pagine dello Spazio: il titolo dello Spazio come ripiego (con il suffisso di
 * piattaforma, mai in solo) e la favicon dello Spazio, applicata a tutte le pagine pubbliche senza ripeterla in
 * ognuna. Senza favicon non c'è nessun link icona, né quello di piattaforma. Le pagine danno il proprio titolo
 * assoluto (`spaceTitleOf`): il template del segmento non raggiunge la pagina dello stesso segmento. */
export async function generateMetadata({
  params,
}: {
  params: Promise<PageParams>;
}): Promise<Metadata> {
  const { blogSlug } = await params;
  const blog = await getPublicBlog(blogSlug);
  return {
    title: await spaceTitleOf(blog ? { title: blog.title, subtitle: blog.subtitle } : {}),
    icons: spaceIcons(blog?.favicon_url),
  };
}

export default function BlogLayout({ children }: { children: ReactNode }) {
  return children;
}
