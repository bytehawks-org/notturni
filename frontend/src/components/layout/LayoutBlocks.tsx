import { getTranslations } from "next-intl/server";
import Link from "next/link";
import type { ReactNode } from "react";

import { renderMarkdown } from "@/lib/markdown";
import type { LayoutBlock, PageLayout, SnippetResult } from "@/lib/types";

/** Blocks of the visual builder shared by the Space and platform layouts, and the page grid. */

/** Optional title over a block. */
export function BlockTitle({ title }: { title?: string }) {
  if (!title) return null;
  return <h2 className="mb-4 font-serif text-2xl font-medium tracking-tight text-foreground">{title}</h2>;
}

/** Markdown text, with the `[[noct:...]]` tags expanded by the backend. */
export async function TextBlock({ block, snippets }: { block: LayoutBlock; snippets: SnippetResult[] }) {
  const tPost = await getTranslations("Post");
  const html = await renderMarkdown(block.markdown ?? "", {
    expandImageLabel: tPost("expandImage"),
    copyCodeLabel: tPost("copyCode"),
    copiedCodeLabel: tPost("copiedCode"),
    snippets,
    idPrefix: `${block.id}-`,
  });
  return (
    <section>
      <BlockTitle title={block.title} />
      <div className="notturni-prose text-[17px] leading-relaxed" dangerouslySetInnerHTML={{ __html: html }} />
    </section>
  );
}

/** An image, with an optional caption and link. External images are plain `<img>`: their host is
 * not in the Next.js image configuration. */
export function ImageBlock({ block }: { block: LayoutBlock }) {
  if (!block.url) return null;
  // eslint-disable-next-line @next/next/no-img-element
  const img = <img src={block.url} alt={block.alt ?? ""} loading="lazy" className="block h-auto w-full rounded-xl" />;
  return (
    <figure className="flex flex-col gap-2">
      {block.link ? (
        <a href={block.link} rel="noopener">
          {img}
        </a>
      ) : (
        img
      )}
      {block.caption && <figcaption className="text-center text-[13px] text-muted">{block.caption}</figcaption>}
    </figure>
  );
}

/** A call-to-action link styled as a button. */
export function ButtonBlock({ block }: { block: LayoutBlock }) {
  if (!block.url || !block.label) return null;
  const primary = block.style !== "secondary";
  const cls = primary
    ? "bg-primary text-background hover:opacity-90"
    : "border border-border bg-surface text-foreground hover:border-primary";
  const internal = block.url.startsWith("/");
  return (
    <div>
      {internal ? (
        <Link href={block.url} className={`inline-block rounded-lg px-5 py-2.5 text-sm font-medium no-underline ${cls}`}>
          {block.label}
        </Link>
      ) : (
        <a href={block.url} rel="noopener" className={`inline-block rounded-lg px-5 py-2.5 text-sm font-medium no-underline ${cls}`}>
          {block.label}
        </a>
      )}
    </div>
  );
}

export function DividerBlock() {
  return <hr className="border-border" />;
}

/** Renders one block; `render` handles the types of the owner (Space or platform). */
export type BlockRenderer = (block: LayoutBlock, place: "main" | "aside" | "column") => Promise<ReactNode> | ReactNode;

/** Blocks common to both owners; `null` when `block.type` is not one of them. */
export async function commonBlock(
  block: LayoutBlock,
  snippets: SnippetResult[],
  render: BlockRenderer,
): Promise<ReactNode | null> {
  switch (block.type) {
    case "text":
      return <TextBlock block={block} snippets={snippets} />;
    case "image":
      return <ImageBlock block={block} />;
    case "button":
      return <ButtonBlock block={block} />;
    case "divider":
      return <DividerBlock />;
    case "columns": {
      const cols = block.columns ?? [];
      const grid = cols.length === 3 ? "md:grid-cols-3" : "md:grid-cols-2";
      const rendered = await Promise.all(cols.map((col) => Promise.all(col.map((b) => render(b, "column")))));
      return (
        <div className={`grid gap-8 ${grid}`}>
          {rendered.map((col, i) => (
            <div key={i} className="flex min-w-0 flex-col gap-8">
              {col.map((node, j) => (
                <div key={cols[i][j].id}>{node}</div>
              ))}
            </div>
          ))}
        </div>
      );
    }
    default:
      return null;
  }
}

/** The page: the main column, with the side column on the right when it has blocks. `wideAside`:
 * 320px (platform home) instead of 300px (Space home). Literal classes: Tailwind does not see built ones. */
export async function LayoutGrid({ layout, render, wideAside = false }: { layout: PageLayout; render: BlockRenderer; wideAside?: boolean }) {
  const [main, aside] = await Promise.all([
    Promise.all(layout.main.map((b) => render(b, "main"))),
    Promise.all(layout.aside.map((b) => render(b, "aside"))),
  ]);
  const mainCol = (
    <div className="flex min-w-0 flex-col gap-10">
      {main.map((node, i) => (
        <div key={layout.main[i].id} data-block={layout.main[i].type}>
          {node}
        </div>
      ))}
    </div>
  );
  if (layout.aside.length === 0) return mainCol;
  const cols = wideAside ? "lg:grid-cols-[minmax(0,1fr)_320px]" : "lg:grid-cols-[minmax(0,1fr)_300px]";
  return (
    <div className={`grid gap-10 lg:gap-16 ${cols}`}>
      {mainCol}
      <aside className="flex flex-col gap-6 text-sm">
        {aside.map((node, i) => (
          <div key={layout.aside[i].id} data-block={layout.aside[i].type}>
            {node}
          </div>
        ))}
      </aside>
    </div>
  );
}
