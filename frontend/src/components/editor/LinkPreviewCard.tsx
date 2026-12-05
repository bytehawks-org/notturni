"use client";

import { Node, mergeAttributes } from "@tiptap/core";
import { NodeViewWrapper, ReactNodeViewRenderer, type NodeViewProps } from "@tiptap/react";
import { Plugin, PluginKey, type Transaction } from "@tiptap/pm/state";
import { useTranslations } from "next-intl";
import { useEffect, useState } from "react";

import { ApiClientError, api } from "@/lib/api";
import { CloseIcon } from "./icons";

/** Link preview card, in the Bluesky style (CLAUDE.md #1). It is a node of its own, not
 * tied to the text of the pasted link. The link text stays freely editable or deletable
 * (even fully, leaving only the card) without affecting the card, which is an independent
 * block just below it.
 *
 * The document stores no preview data (title, description, image). It stores only the URL.
 * The title, description and image are loaded again each time the editor opens, through
 * GET /api/v1/link-preview. This follows the same "no snapshot" principle already used for
 * the author's public name (CLAUDE.md #1). The backend now keeps its own cache (Redis and a
 * dedicated table, deduplicated by URL; see app/domain/link_preview.py). So the external URL
 * is not fetched again on every open. A successful preview stays valid for one week before
 * it is checked live again. In Markdown, the node is saved as a link with `title="card"`
 * (`[url](url "card")`, the same convention as `sensitive` on images). See the ProseMirror
 * plugin below for how a link with that marker, loaded from an existing post, is promoted
 * back to a card in the editor. */
function LinkPreviewCardView({ node, deleteNode }: NodeViewProps) {
  const t = useTranslations("LinkPreviewCard");
  const href = node.attrs.href as string;
  const [preview, setPreview] = useState<{ title: string | null; description: string | null; image: string | null } | null>(
    null
  );
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let cancelled = false;
    api.linkPreview
      .get(href)
      .then((p) => {
        if (!cancelled) setPreview(p);
      })
      .catch((err) => {
        if (!cancelled) {
          setFailed(true);
          if (!(err instanceof ApiClientError)) throw err;
        }
      });
    return () => {
      cancelled = true;
    };
  }, [href]);

  let hostname = href;
  try {
    hostname = new URL(href).hostname;
  } catch {
    // href is invalid or relative. Show the text as it is.
  }

  return (
    <NodeViewWrapper as="div" contentEditable={false} className="relative my-3 max-w-md">
      <a
        href={href}
        target="_blank"
        rel="noopener noreferrer nofollow"
        onClick={(e) => e.preventDefault()}
        className="block overflow-hidden rounded-xl border border-border transition hover:border-primary/50"
      >
        {preview?.image && (
          // eslint-disable-next-line @next/next/no-img-element -- arbitrary external URL
          <img src={preview.image} alt="" className="h-40 w-full object-cover" />
        )}
        <div className="p-3">
          <p className="text-xs text-muted">{hostname}</p>
          <p className="mt-0.5 line-clamp-2 text-sm font-medium text-foreground">
            {/* The loading text shows only until the response arrives. Once it arrives
                (even with title, description and image all null, for example an
                unreachable site), the card falls back to the URL at once. It does not
                stay stuck on the loading text. */}
            {preview ? preview.title || href : failed ? href : t("loading")}
          </p>
          {preview?.description && (
            <p className="mt-1 line-clamp-2 text-xs text-muted">{preview.description}</p>
          )}
        </div>
      </a>
      <button
        type="button"
        onClick={() => deleteNode()}
        title={t("removePreview")}
        className="absolute right-2 top-2 flex h-7 w-7 items-center justify-center rounded-full bg-foreground/70 text-background"
      >
        <CloseIcon />
      </button>
    </NodeViewWrapper>
  );
}

export const LinkPreviewCard = Node.create({
  name: "linkPreviewCard",
  group: "block",
  atom: true,
  draggable: true,
  selectable: true,

  addAttributes() {
    return {
      href: { default: null },
    };
  },

  parseHTML() {
    return [{ tag: "div[data-link-preview-card]" }];
  },

  renderHTML({ HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { "data-link-preview-card": "" })];
  },

  addNodeView() {
    return ReactNodeViewRenderer(LinkPreviewCardView);
  },

  addStorage() {
    return {
      markdown: {
        // eslint-disable-next-line @typescript-eslint/no-explicit-any -- MarkdownSerializerState is not typed by tiptap-markdown
        serialize: (state: any, node: any) => {
          state.write(`[${node.attrs.href}](${node.attrs.href} "card")`);
          state.closeBlock(node);
        },
      },
    };
  },

  // An existing post or page stores the card as a normal link with
  // title="card". markdown-it knows nothing about this custom node. It parses
  // the link as a `link` mark. This plugin promotes it to a card as soon as the
  // document loads into the editor. It replaces the paragraph that contains only
  // that link with a linkPreviewCard node.
  addProseMirrorPlugins() {
    const nodeName = this.name;
    return [
      new Plugin({
        key: new PluginKey("linkPreviewCardUpgrade"),
        appendTransaction(transactions, _oldState, newState) {
          if (!transactions.some((t) => t.docChanged)) return null;
          const cardType = newState.schema.nodes[nodeName];
          if (!cardType) return null;

          let tr: Transaction | null = null;
          newState.doc.descendants((node, pos) => {
            if (tr) return false;
            if (node.type.name !== "paragraph" || node.childCount !== 1) return true;
            const child = node.firstChild;
            if (!child || !child.isText || !child.text) return true;
            const linkMark = child.marks.find((m) => m.type.name === "link");
            if (!linkMark || linkMark.attrs.title !== "card") return true;

            tr = newState.tr.replaceWith(pos, pos + node.nodeSize, cardType.create({ href: linkMark.attrs.href }));
            return false;
          });
          return tr;
        },
      }),
    ];
  },
});
