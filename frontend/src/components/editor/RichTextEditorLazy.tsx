"use client";

import dynamic from "next/dynamic";

import type { RichTextEditorProps } from "./RichTextEditor";

// TipTap (StarterKit plus table, image, link and markdown extensions) is the
// heaviest bundle of the editor. It loads only when the user opens a page
// that uses RichTextEditor (dashboard or admin, never a public page). It does
// not land in the route chunk that loads at once.
const LazyRichTextEditor = dynamic(() => import("./RichTextEditor").then((m) => m.RichTextEditor), {
  ssr: false,
  loading: () => <div className="h-64 animate-pulse rounded-xl border border-border bg-surface" />,
});

export function RichTextEditor(props: RichTextEditorProps) {
  return <LazyRichTextEditor {...props} />;
}
