"use client";

import { useTranslations } from "next-intl";
import ImageExtension from "@tiptap/extension-image";
import LinkExtension from "@tiptap/extension-link";
import Placeholder from "@tiptap/extension-placeholder";
import { TextSelection } from "@tiptap/pm/state";
import { Table } from "@tiptap/extension-table";
import TableCell from "@tiptap/extension-table-cell";
import TableHeader from "@tiptap/extension-table-header";
import TableRow from "@tiptap/extension-table-row";
import type { Editor } from "@tiptap/react";
import { EditorContent, useEditor, useEditorState } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import Image from "next/image";
import { useCallback, useEffect, useRef, useState } from "react";
import { Markdown, type MarkdownNodeSpec, type MarkdownStorage } from "tiptap-markdown";

import { api } from "@/lib/api";
import type { GalleryItem } from "@/lib/gallery";
import { MAX_NOTE_LENGTH, type PostNote } from "@/lib/types";

import {
  AlignCenterIcon,
  AlignLeftIcon,
  AlignRightIcon,
  BulletListIcon,
  ChevronDownIcon,
  ImageIcon,
  LinkIcon,
  NoteIcon,
  OrderedListIcon,
  QuoteIcon,
  RedoIcon,
  TableIcon,
  UnderlineIcon,
  UndoIcon,
} from "./icons";
import { ImagePickerModal, type PickedImage } from "./ImagePickerModal";
import { LinkPreviewCard } from "./LinkPreviewCard";
import { MermaidPreview } from "./MermaidPreview";
import { CodeBlockNode, HeadingNode, ParagraphNode, TextAlignExtension, UnderlineMark } from "./markdownFormatting";
import { LinkModal, type LinkModalValue } from "./LinkModal";
import { NoteModal, type NoteModalValue } from "./NoteModal";
import { sensitiveImageNodeView } from "./SensitiveImageNodeView";
import { GalleryExtension, clampGalleryItems, insertGalleryBlock } from "./GalleryExtension";
import { GalleryAddContext, galleryNodeView } from "./GalleryNodeView";

export interface RichTextEditorProps {
  /** Initial content in Markdown. The backend only saves and reads Markdown. */
  value: string;
  onChange: (markdown: string) => void;
  /** Blog slug. It is needed to upload embedded images to the storage backend and
   * for @mention autocomplete. It is absent for content not tied to a blog
   * (for example, static platform pages). In that case the "Image" button and
   * @mentions are disabled. */
  blogSlug?: string;
  authFetch: <T>(fn: (token: string) => Promise<T>) => Promise<T>;
  placeholder?: string;
  /** Footnotes of the post. They are absent for content that does not support
   * them (for example, static pages, CLAUDE.md #1). In that case the "Note" button
   * and the notes list are not shown. */
  notes?: PostNote[];
  onNotesChange?: (notes: PostNote[]) => void;
  /** Extra controls (for example, category or publication status) shown
   * above the formatting buttons, inside the same toolbar. This keeps them
   * visible together with it. RichTextEditor does not care what they contain.
   * The caller builds its own controls (for example, `CategorySelect`). */
  toolbarEnd?: React.ReactNode;
  /** If true (default), the toolbar stays visible at the top of the screen
   * while the user scrolls a long content. Turn it off when the editor is
   * nested in a short form inside a longer page (for example, the "Add translation"
   * form). A second fixed bar would be out of context there. */
  stickyToolbar?: boolean;
}

// Compact buttons so they all fit on one row. The row scrolls horizontally
// (overflow-x-auto on the container) only when there is not enough space.
// It does not wrap onto several rows as the previous version did.
function ToolbarButton({
  active,
  disabled,
  onClick,
  title,
  children,
}: {
  active?: boolean;
  disabled?: boolean;
  onClick: () => void;
  title: string;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      disabled={disabled}
      onMouseDown={(e) => e.preventDefault()} // non rubare il focus all'editor
      onClick={onClick}
      className={`inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-sm transition disabled:opacity-30 disabled:cursor-not-allowed [&>svg]:h-4 [&>svg]:w-4 ${
        active ? "bg-primary/10 text-primary" : "text-foreground/70 hover:bg-foreground/5 hover:text-foreground"
      }`}
    >
      {children}
    </button>
  );
}

function ToolbarDivider() {
  return <span className="mx-1 h-6 w-px shrink-0 bg-border" />;
}

interface MentionCandidate {
  username: string;
  display_name: string | null;
  avatar_url: string | null;
}

// The `@` must be at the start of a line or preceded by a space. Then come 0 to 32
// characters in the username format (see app/domain/usernames.py).
const MENTION_TRIGGER_RE = /(?:^|\s)@([a-z0-9_-]{0,32})$/;

/** @mention autocomplete in the editor. It detects the typing of `@word` and suggests
 * the blog's users. On selection, it inserts `@username ` as plain text. The Markdown stays
 * clean, and the link is built at render time (see src/lib/markdown.ts). If the blog has
 * mentions turned off, the endpoint returns nothing and the menu does not appear.
 * Without `blogSlug` (content not tied to a blog, for example platform pages),
 * the autocomplete stays off. */
function useMentionAutocomplete(
  editor: Editor | null,
  blogSlug: string | undefined,
  authFetch: <T>(fn: (token: string) => Promise<T>) => Promise<T>
) {
  const [anchor, setAnchor] = useState<{
    from: number;
    to: number;
    query: string;
    left: number;
    top: number;
  } | null>(null);
  const [items, setItems] = useState<MentionCandidate[]>([]);
  const [index, setIndex] = useState(0);

  const anchorRef = useRef(anchor);
  const itemsRef = useRef(items);
  const indexRef = useRef(index);
  useEffect(() => {
    anchorRef.current = anchor;
    itemsRef.current = items;
    indexRef.current = index;
  });

  const close = useCallback(() => {
    setAnchor(null);
    setItems([]);
    setIndex(0);
  }, []);

  const applyMention = useCallback(
    (candidate: MentionCandidate) => {
      const current = anchorRef.current;
      if (!editor || !current) return;
      editor
        .chain()
        .focus()
        .insertContentAt({ from: current.from, to: current.to }, `@${candidate.username} `)
        .run();
      close();
    },
    [editor, close]
  );

  useEffect(() => {
    if (!editor || !blogSlug) return;
    const detect = () => {
      const { selection } = editor.state;
      if (!selection.empty) return close();
      const { $from } = selection;
      const textBefore = $from.parent.textBetween(
        Math.max(0, $from.parentOffset - 60),
        $from.parentOffset,
        undefined,
        "￼"
      );
      const match = MENTION_TRIGGER_RE.exec(textBefore);
      if (!match) return close();
      const from = selection.from - match[1].length - 1;
      const coords = editor.view.coordsAtPos(from);
      setAnchor({ from, to: selection.from, query: match[1], left: coords.left, top: coords.bottom + 4 });
    };
    editor.on("selectionUpdate", detect);
    editor.on("update", detect);
    return () => {
      editor.off("selectionUpdate", detect);
      editor.off("update", detect);
    };
  }, [editor, blogSlug, close]);

  const query = anchor?.query;
  const open = anchor !== null;
  useEffect(() => {
    if (!open || !blogSlug) return;
    const handle = setTimeout(() => {
      authFetch((token) => api.blogs.mentionableUsers(token, blogSlug, query ?? ""))
        .then((list) => {
          setItems(list);
          setIndex(0);
        })
        .catch(() => setItems([]));
    }, 120);
    return () => clearTimeout(handle);
  }, [open, query, blogSlug, authFetch]);

  useEffect(() => {
    if (!editor) return;
    const dom = editor.view.dom;
    const onKeyDown = (event: KeyboardEvent) => {
      if (!anchorRef.current || itemsRef.current.length === 0) return;
      const count = itemsRef.current.length;
      if (event.key === "ArrowDown") {
        event.preventDefault();
        setIndex((i) => (i + 1) % count);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        setIndex((i) => (i - 1 + count) % count);
      } else if (event.key === "Enter" || event.key === "Tab") {
        event.preventDefault();
        applyMention(itemsRef.current[indexRef.current]);
      } else if (event.key === "Escape") {
        event.preventDefault();
        close();
      }
    };
    dom.addEventListener("keydown", onKeyDown, true);
    return () => dom.removeEventListener("keydown", onKeyDown, true);
  }, [editor, applyMention, close]);

  if (!anchor || items.length === 0) return null;
  return (
    <ul
      style={{ position: "fixed", left: anchor.left, top: anchor.top, zIndex: 50 }}
      className="max-h-56 w-64 overflow-auto rounded-lg border border-border bg-surface py-1 text-sm shadow-soft"
    >
      {items.map((item, i) => (
        <li key={item.username}>
          <button
            type="button"
            onMouseDown={(e) => {
              e.preventDefault();
              applyMention(item);
            }}
            className={`flex w-full items-center gap-2 px-3 py-1.5 text-left ${
              i === index ? "bg-primary/10 text-foreground" : "text-foreground/80 hover:bg-foreground/5"
            }`}
          >
            {item.avatar_url ? (
              <Image
                src={item.avatar_url}
                alt=""
                width={24}
                height={24}
                className="h-6 w-6 shrink-0 rounded-full object-cover"
                unoptimized
              />
            ) : (
              <span
                className="grid h-6 w-6 shrink-0 place-items-center rounded-full text-[11px] font-semibold text-white"
                style={{ background: mentionAvatarHue(item.username) }}
                aria-hidden="true"
              >
                {item.username[0]?.toUpperCase()}
              </span>
            )}
            <span className="font-medium">{item.username}</span>
            {item.display_name && <span className="truncate text-muted">· {item.display_name}</span>}
          </button>
        </li>
      ))}
    </ul>
  );
}

const mentionAvatarHue = (s: string) =>
  `oklch(0.55 0.06 ${[...s].reduce((a, c) => a + c.charCodeAt(0), 0) % 360})`;

const DEFAULT_TOOLBAR_STATE = {
  bold: false,
  italic: false,
  strike: false,
  underline: false,
  code: false,
  codeBlock: false,
  codeBlockLanguage: "",
  codeBlockLineNumbers: false,
  mermaidSource: null as string | null,
  link: false,
  heading1: false,
  heading2: false,
  heading3: false,
  heading4: false,
  blockquote: false,
  bulletList: false,
  orderedList: false,
  inTable: false,
  alignLeft: false,
  alignCenter: false,
  alignRight: false,
  canUndo: false,
  canRedo: false,
};

/** Image serializer. Its output is the same as the stock prosemirror-markdown one,
 * plus a closed block. Without it, a paragraph after an image is glued to it
 * (`![a](u)text`). Parsing still comes from the default spec of tiptap-markdown. */
const serializeImageBlock: MarkdownNodeSpec["serialize"] = (state, node) => {
  const alt = String(node.attrs.alt ?? "");
  const src = String(node.attrs.src ?? "").replace(/[()]/g, "\\$&");
  const title = node.attrs.title ? ` "${String(node.attrs.title).replace(/"/g, '\\"')}"` : "";
  state.write(`![${state.esc(alt)}](${src}${title})`);
  state.closeBlock(node);
};

/** Image extension used by the editor. It has the sensitive node view and the block-closing Markdown output. */
export const EditorImageExtension = ImageExtension.extend({
  addNodeView: sensitiveImageNodeView,
  addStorage() {
    return { markdown: { serialize: serializeImageBlock } };
  },
});

/** Gallery block with its editor node view (remove, reorder, alt text, add). */
export const EditorGalleryExtension = GalleryExtension.extend({
  addNodeView: galleryNodeView,
});

function pickedToGalleryItem(image: PickedImage): GalleryItem {
  return {
    url: image.url,
    alt: "",
    title: image.is_sensitive ? "sensitive" : undefined,
    sensitive: image.is_sensitive,
    categories: [],
  };
}

export function RichTextEditor({
  value,
  onChange,
  blogSlug,
  authFetch,
  placeholder,
  notes = [],
  onNotesChange,
  toolbarEnd,
  stickyToolbar = true,
}: RichTextEditorProps) {
  const t = useTranslations("RichTextEditor");
  const [uploadError, setUploadError] = useState<string | null>(null);
  const [imagePickerOpen, setImagePickerOpen] = useState(false);
  // Position of the gallery node that the picker adds images to (null: normal insert).
  const [galleryTarget, setGalleryTarget] = useState<number | null>(null);
  // "create": a new note inserted at the cursor. "edit": changes the bibliographic
  // fields of a note already in the list below the editor (idx is set, and no new
  // marker is inserted into the text).
  const [linkModal, setLinkModal] = useState<{ initial: LinkModalValue; editing: boolean } | null>(null);
  const [noteModal, setNoteModal] = useState<{ mode: "create" | "edit"; idx?: number } | null>(null);
  // Second toolbar row (lists, table, note). Hidden by default. It leaves room
  // for future additions, so there is no need to choose now which buttons to
  // move out of the first row, which is always visible.
  const [showRow2, setShowRow2] = useState(false);
  // Snapshot taken once, on the first render. The initial editor content must not
  // follow every change of `value`. The editor itself changes it through onUpdate.
  // Only the "arrived late" case is handled, in the effect below: the GET of the
  // post is still running at mount.
  const [initialValue] = useState(value);
  const syncedLateValueRef = useRef(false);

  const editor = useEditor({
    immediatelyRender: false,
    extensions: [
      StarterKit.configure({ link: false, underline: false, paragraph: false, heading: false, codeBlock: false }),
      ParagraphNode,
      HeadingNode,
      CodeBlockNode,
      UnderlineMark,
      TextAlignExtension,
      LinkExtension.configure({ openOnClick: false, autolink: true }),
      EditorImageExtension,
      EditorGalleryExtension,
      Placeholder.configure({ placeholder: placeholder ?? t("placeholder") }),
      // resizable:false. A saved column width cannot be shown in a pipe Markdown table,
      // which has no such concept. Table.addExtensions() should already include Row, Cell
      // and Header. In practice the schema does not register them, so they are added explicitly.
      Table.configure({ resizable: false }),
      TableRow,
      TableHeader,
      TableCell,
      LinkPreviewCard,
      Markdown.configure({ html: false, linkify: true, tightLists: true }),
    ],
    content: initialValue,
    editorProps: {
      attributes: {
        class: "notturni-prose min-h-64 max-w-none text-lg leading-relaxed text-foreground focus:outline-none",
      },
      // Pasting a bare URL (Bluesky style, CLAUDE.md #1): the link stays free,
      // editable text. The card appears as its own block just below it. See
      // LinkPreviewCard for the reason behind this choice.
      handlePaste: (view, event) => {
        const text = event.clipboardData?.getData("text/plain")?.trim();
        if (!text || !/^https?:\/\/\S+$/i.test(text)) return false;

        const { state } = view;
        const { schema } = state;
        const linkMarkType = schema.marks.link;
        const cardNodeType = schema.nodes.linkPreviewCard;
        const paragraphType = schema.nodes.paragraph;
        if (!linkMarkType || !cardNodeType || !paragraphType) return false;

        const linkedText = schema.text(text, [linkMarkType.create({ href: text })]);
        let tr = state.tr.replaceSelectionWith(linkedText, false);
        const $pos = tr.doc.resolve(tr.selection.from);
        const afterParagraph = $pos.after($pos.depth);
        const card = cardNodeType.create({ href: text });
        const emptyParagraph = paragraphType.create();
        // An empty line right after the card, so the user can keep writing
        // without creating a new paragraph by hand first.
        tr = tr
          .insert(afterParagraph, card)
          .insert(afterParagraph + card.nodeSize, emptyParagraph);
        tr = tr.setSelection(TextSelection.near(tr.doc.resolve(afterParagraph + card.nodeSize + 1)));
        view.dispatch(tr.scrollIntoView());
        return true;
      },
    },
    onUpdate: ({ editor }) => {
      const markdownStorage = editor.storage as unknown as { markdown: MarkdownStorage };
      onChange(markdownStorage.markdown.getMarkdown());
    },
  });

  const mentionMenu = useMentionAutocomplete(editor, blogSlug, authFetch);

  // If the content arrives asynchronously after mount (for example, the GET of the post
  // is still running at the first render), resync the editor once.
  useEffect(() => {
    if (editor && !syncedLateValueRef.current && editor.isEmpty && value && value !== initialValue) {
      editor.commands.setContent(value);
      syncedLateValueRef.current = true;
    }
  }, [editor, value, initialValue]);

  // useEditorState reflects the state only from the first transaction after the
  // editor is created. Its listeners attach a moment later. Until one transaction
  // happens, it stays on its initial snapshot with editor=null, even if `editor`
  // above is already ready. That is why the fallback below exists, and there is no
  // second gate on "!editor". Otherwise the toolbar and content would never appear.
  // The user could not produce the first transaction without already being able to use the editor.
  const state = useEditorState({
    editor,
    selector: (ctx) =>
      ctx.editor
        ? {
            bold: ctx.editor.isActive("bold"),
            italic: ctx.editor.isActive("italic"),
            strike: ctx.editor.isActive("strike"),
            underline: ctx.editor.isActive("underline"),
            code: ctx.editor.isActive("code"),
            codeBlock: ctx.editor.isActive("codeBlock"),
            codeBlockLanguage: (ctx.editor.getAttributes("codeBlock").language as string | null) ?? "",
            codeBlockLineNumbers: Boolean(ctx.editor.getAttributes("codeBlock").lineNumbers),
            // text of the Mermaid block under the cursor, for the live preview
            mermaidSource:
              ctx.editor.isActive("codeBlock") && ctx.editor.getAttributes("codeBlock").language === "mermaid"
                ? ctx.editor.state.selection.$from.parent.textContent
                : null,
            link: ctx.editor.isActive("link"),
            heading1: ctx.editor.isActive("heading", { level: 1 }),
            heading2: ctx.editor.isActive("heading", { level: 2 }),
            heading3: ctx.editor.isActive("heading", { level: 3 }),
            heading4: ctx.editor.isActive("heading", { level: 4 }),
            blockquote: ctx.editor.isActive("blockquote"),
            bulletList: ctx.editor.isActive("bulletList"),
            orderedList: ctx.editor.isActive("orderedList"),
            inTable: ctx.editor.isActive("table"),
            alignLeft: ctx.editor.isActive({ textAlign: "left" }),
            alignCenter: ctx.editor.isActive({ textAlign: "center" }),
            alignRight: ctx.editor.isActive({ textAlign: "right" }),
            canUndo: ctx.editor.can().undo(),
            canRedo: ctx.editor.can().redo(),
          }
        : null,
  }) ?? DEFAULT_TOOLBAR_STATE;

  if (!editor) return null;

  /** Opens the "Link" modal. On an existing link, it selects the whole link and fills in the URL and text.
   * With a text selection, it uses that selection as the link text. With an empty cursor, the text is chosen in the modal. */
  function setLink() {
    const ed = editor!;
    const existing = (ed.getAttributes("link").href as string | undefined) ?? "";
    if (existing) ed.chain().extendMarkRange("link").run();
    const { from, to } = ed.state.selection;
    const text = ed.state.doc.textBetween(from, to, " ");
    setLinkModal({ initial: { url: existing, text: text === existing ? "" : text }, editing: Boolean(existing) });
  }

  function handleLinkSave({ url, text }: LinkModalValue) {
    const ed = editor!;
    ed.chain()
      .focus()
      .extendMarkRange("link")
      .insertContent({ type: "text", text: text || url, marks: [{ type: "link", attrs: { href: url } }] })
      .run();
    // The link mark must not spill over onto the text typed after it
    ed.chain().focus().unsetMark("link").run();
    setLinkModal(null);
  }

  function handleLinkRemove() {
    editor!.chain().focus().extendMarkRange("link").unsetLink().run();
    setLinkModal(null);
  }

  /** Opens the "Note" modal (mockup 1d), with the same style as `ContentWarningModal`.
   * It replaces the blocking window.prompt, using the same principle as the ALT and sensitive
   * pills on images (SensitiveImageNodeView). The cursor position does not need to be computed.
   * The modal is a centered overlay, not an anchored popover. The current editor selection is
   * still kept, and it is used only on save, to insert the marker. */
  function openNoteModal() {
    if (!onNotesChange || !editor) return;
    setNoteModal({ mode: "create" });
  }

  function openEditNoteModal(idx: number) {
    if (!onNotesChange) return;
    setNoteModal({ mode: "edit", idx });
  }

  /** In "create" mode, it inserts the marker `[n](#nota-n)` at the cursor. It is a real link
   * node, so it survives the Markdown serializer round-trip. It also adds the note to the list.
   * In "edit" mode, it updates the existing note and leaves the post body untouched. */
  function handleNoteModalSave(value: NoteModalValue) {
    if (!onNotesChange || !noteModal || !editor) return;
    if (value.content.length > MAX_NOTE_LENGTH) {
      setUploadError(t("noteTooLong", { max: MAX_NOTE_LENGTH }));
      return;
    }
    if (noteModal.mode === "edit" && noteModal.idx !== undefined) {
      const idx = noteModal.idx;
      onNotesChange(notes.map((n) => (n.idx === idx ? { ...n, ...value } : n)));
      return;
    }
    const nextIdx = notes.reduce((max, n) => Math.max(max, n.idx), 0) + 1;
    editor
      .chain()
      .focus()
      .insertContent({
        type: "text",
        text: String(nextIdx),
        marks: [{ type: "link", attrs: { href: `#nota-${nextIdx}` } }],
      })
      // The link mark stays active. Remove it at once, so the text after it does not end up inside it
      .unsetMark("link")
      .run();
    onNotesChange([...notes, { idx: nextIdx, ...value }]);
  }

  function updateNote(idx: number, content: string) {
    if (!onNotesChange) return;
    onNotesChange(notes.map((n) => (n.idx === idx ? { ...n, content } : n)));
  }

  function removeNote(idx: number) {
    if (!onNotesChange) return;
    onNotesChange(notes.filter((n) => n.idx !== idx));
    // Also removes the [idx](#nota-idx) markers left in the text
    const ranges: [number, number][] = [];
    editor!.state.doc.descendants((node, pos) => {
      if (
        node.isText &&
        node.marks.some((m) => m.type.name === "link" && m.attrs.href === `#nota-${idx}`)
      ) {
        ranges.push([pos, pos + node.nodeSize]);
      }
    });
    if (ranges.length > 0) {
      const tr = editor!.state.tr;
      ranges.sort((a, b) => b[0] - a[0]).forEach(([from, to]) => tr.delete(from, to));
      editor!.view.dispatch(tr);
    }
  }

  /** Inserts an image that is already uploaded (a direct upload, or a pick from the blog library
   * or from all of the user's blogs, ImagePickerModal) at the cursor. The ALT text and the warning
   * categories are set after insertion, through the pills overlaid on the image (Bluesky style,
   * CLAUDE.md #2/#3). There is no blocking window.prompt anymore. An empty paragraph right after
   * it lets the user keep writing without creating one by hand. */
  /** Inserts a gallery (multiple upload) at the cursor, followed by an empty paragraph. */
  function insertGalleryFromPicker(images: PickedImage[]) {
    const items = clampGalleryItems(images.map(pickedToGalleryItem));
    if (items.length === 0) return;
    insertGalleryBlock(editor!, items);
  }

  /** Adds images to an existing gallery (at position `pos`), up to GALLERY_MAX. */
  function addImagesToGallery(pos: number, images: PickedImage[]) {
    const current = editor!.state.doc.nodeAt(pos);
    if (!current || current.type.name !== "gallery" || images.length === 0) return;
    const items = clampGalleryItems([
      ...clampGalleryItems(current.attrs.items),
      ...images.map(pickedToGalleryItem),
    ]);
    editor!.view.dispatch(editor!.state.tr.setNodeMarkup(pos, undefined, { ...current.attrs, items }));
  }

  function insertImage(media: PickedImage) {
    editor!
      .chain()
      .focus()
      .insertContent([
        { type: "image", attrs: { src: media.url, title: media.is_sensitive ? "sensitive" : null } },
        { type: "paragraph" },
      ])
      .run();
  }

  return (
    <div>
      {/* Resta visibile durante lo scroll di un contenuto lungo (altrimenti
          bisognerebbe risalire alla cima della pagina per riprendere in
          mano la formattazione). Su mobile i pulsanti scorrono in
          orizzontale invece di andare a capo su più righe, che
          occuperebbero troppo spazio verticale una volta fissati in alto. */}
      <div className={stickyToolbar ? "sticky top-0 z-20 -mx-1 border-b border-border bg-background px-1 pb-3 pt-2" : "mb-3"}>
        {toolbarEnd && (
          <div className="mb-3 flex flex-wrap items-end gap-3">{toolbarEnd}</div>
        )}
        <div className="flex flex-nowrap items-center gap-0.5 overflow-x-auto text-foreground/70">
        <ToolbarButton title={t("undo")} disabled={!state.canUndo} onClick={() => editor.chain().focus().undo().run()}>
          <UndoIcon />
        </ToolbarButton>
        <ToolbarButton title={t("redo")} disabled={!state.canRedo} onClick={() => editor.chain().focus().redo().run()}>
          <RedoIcon />
        </ToolbarButton>

        <ToolbarDivider />

        <ToolbarButton
          title={t("heading1")}
          active={state.heading1}
          onClick={() => editor.chain().focus().toggleHeading({ level: 1 }).run()}
        >
          <span className="font-bold">H1</span>
        </ToolbarButton>
        <ToolbarButton
          title={t("heading2")}
          active={state.heading2}
          onClick={() => editor.chain().focus().toggleHeading({ level: 2 }).run()}
        >
          <span className="font-bold">H2</span>
        </ToolbarButton>
        <ToolbarButton
          title={t("heading3")}
          active={state.heading3}
          onClick={() => editor.chain().focus().toggleHeading({ level: 3 }).run()}
        >
          <span className="font-bold">H3</span>
        </ToolbarButton>
        <ToolbarButton
          title={t("heading4")}
          active={state.heading4}
          onClick={() => editor.chain().focus().toggleHeading({ level: 4 }).run()}
        >
          <span className="font-bold">H4</span>
        </ToolbarButton>

        <ToolbarDivider />

        <ToolbarButton title={t("bold")} active={state.bold} onClick={() => editor.chain().focus().toggleBold().run()}>
          <span className="font-bold">B</span>
        </ToolbarButton>
        <ToolbarButton title={t("italic")} active={state.italic} onClick={() => editor.chain().focus().toggleItalic().run()}>
          <span className="italic">I</span>
        </ToolbarButton>
        <ToolbarButton
          title={t("underline")}
          active={state.underline}
          onClick={() => editor.chain().focus().toggleUnderline().run()}
        >
          <UnderlineIcon />
        </ToolbarButton>
        <ToolbarButton
          title={t("strike")}
          active={state.strike}
          onClick={() => editor.chain().focus().toggleStrike().run()}
        >
          <span className="line-through">S</span>
        </ToolbarButton>

        <ToolbarDivider />

        <ToolbarButton
          title={t("alignLeft")}
          active={state.alignLeft}
          onClick={() => editor.chain().focus().setTextAlign("left").run()}
        >
          <AlignLeftIcon />
        </ToolbarButton>
        <ToolbarButton
          title={t("alignCenter")}
          active={state.alignCenter}
          onClick={() => editor.chain().focus().setTextAlign("center").run()}
        >
          <AlignCenterIcon />
        </ToolbarButton>
        <ToolbarButton
          title={t("alignRight")}
          active={state.alignRight}
          onClick={() => editor.chain().focus().setTextAlign("right").run()}
        >
          <AlignRightIcon />
        </ToolbarButton>

        <ToolbarDivider />

        <ToolbarButton
          title={t("quote")}
          active={state.blockquote}
          onClick={() => editor.chain().focus().toggleBlockquote().run()}
        >
          <QuoteIcon />
        </ToolbarButton>
        <ToolbarButton title={t("code")} active={state.code} onClick={() => editor.chain().focus().toggleCode().run()}>
          <span className="font-mono text-xs">{"</>"}</span>
        </ToolbarButton>
        <ToolbarButton title={t("link")} active={state.link} onClick={setLink}>
          <LinkIcon />
        </ToolbarButton>
        {blogSlug && (
          <ToolbarButton title={t("image")} onClick={() => setImagePickerOpen(true)}>
            <ImageIcon />
          </ToolbarButton>
        )}

        <ToolbarButton
          title={showRow2 ? t("collapseRow2") : t("expandRow2")}
          active={showRow2}
          onClick={() => setShowRow2((v) => !v)}
        >
          <span className={`inline-block transition-transform ${showRow2 ? "rotate-180" : ""}`}>
            <ChevronDownIcon />
          </span>
        </ToolbarButton>
        </div>

        {showRow2 && (
          <div className="mt-0.5 flex flex-nowrap items-center gap-0.5 overflow-x-auto text-foreground/70">
            <ToolbarButton
              title={t("orderedList")}
              active={state.orderedList}
              onClick={() => editor.chain().focus().toggleOrderedList().run()}
            >
              <OrderedListIcon />
            </ToolbarButton>
            <ToolbarButton
              title={t("bulletList")}
              active={state.bulletList}
              onClick={() => editor.chain().focus().toggleBulletList().run()}
            >
              <BulletListIcon />
            </ToolbarButton>

            <ToolbarDivider />

            <ToolbarButton
              title={t("table")}
              active={state.inTable}
              onClick={() =>
                editor.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run()
              }
            >
              <TableIcon />
            </ToolbarButton>
            {state.inTable && (
              <>
                <ToolbarButton title={t("addColumnTitle")} onClick={() => editor.chain().focus().addColumnAfter().run()}>
                  <span className="text-xs">{t("addColumn")}</span>
                </ToolbarButton>
                <ToolbarButton title={t("addRowTitle")} onClick={() => editor.chain().focus().addRowAfter().run()}>
                  <span className="text-xs">{t("addRow")}</span>
                </ToolbarButton>
                <ToolbarButton title={t("deleteTableTitle")} onClick={() => editor.chain().focus().deleteTable().run()}>
                  <span className="text-xs text-red-700">{t("deleteTable")}</span>
                </ToolbarButton>
              </>
            )}

            {onNotesChange && (
              <>
                <ToolbarDivider />
                <ToolbarButton title={t("note")} onClick={openNoteModal}>
                  <NoteIcon />
                </ToolbarButton>
              </>
            )}

            <ToolbarDivider />

            {/* Temporaneamente in seconda riga, non più tra i pulsanti sempre
                visibili: alcuni problemi da analizzare più avanti prima di
                promuoverlo di nuovo in prima riga (richiesta esplicita). */}
            <ToolbarButton
              title={t("codeBlock")}
              active={state.codeBlock}
              onClick={() => editor.chain().focus().toggleCodeBlock().run()}
            >
              <span className="font-mono text-xs">{"{ }"}</span>
            </ToolbarButton>
            <ToolbarButton
              title={t("mermaidInsert")}
              active={state.mermaidSource !== null}
              onClick={() => {
                // after the current block, never over the selection (insertContent would replace a selected text);
                // an empty paragraph is replaced
                const { $from } = editor.state.selection;
                const block = { type: "codeBlock", attrs: { language: "mermaid" }, content: [{ type: "text", text: t("mermaidTemplate") }] };
                const at =
                  $from.depth === 0
                    ? $from.pos
                    : $from.node(1).content.size === 0
                      ? { from: $from.before(1), to: $from.after(1) }
                      : $from.after(1);
                editor.chain().focus().insertContentAt(at, block).run();
              }}
            >
              <svg viewBox="0 0 18 18" width="15" height="15" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true">
                <rect x="1.5" y="2" width="5" height="4" rx="1" />
                <rect x="11.5" y="2" width="5" height="4" rx="1" />
                <rect x="6.5" y="12" width="5" height="4" rx="1" />
                <path d="M4 6v3h10V6M9 9v3" />
              </svg>
            </ToolbarButton>
            {state.codeBlock && (
              <>
                <input
                  type="text"
                  value={state.codeBlockLanguage}
                  onChange={(e) =>
                    editor
                      .chain()
                      .focus()
                      .updateAttributes("codeBlock", { language: e.target.value.trim().toLowerCase() || null })
                      .run()
                  }
                  placeholder={t("codeBlockLanguagePlaceholder")}
                  title={t("codeBlockLanguageTitle")}
                  className="h-8 w-24 shrink-0 rounded-md border border-border bg-transparent px-2 text-xs text-foreground focus:outline-none focus:border-primary"
                />
                <ToolbarButton
                  title={t("codeBlockLineNumbers")}
                  active={state.codeBlockLineNumbers}
                  onClick={() =>
                    editor.chain().focus().updateAttributes("codeBlock", { lineNumbers: !state.codeBlockLineNumbers }).run()
                  }
                >
                  <span className="font-mono text-[10px]">#</span>
                </ToolbarButton>
              </>
            )}
          </div>
        )}
      </div>

      {(imagePickerOpen || galleryTarget !== null) && blogSlug && (
        <ImagePickerModal
          blogSlug={blogSlug}
          authFetch={authFetch}
          onSelect={
            galleryTarget !== null
              ? (image) => addImagesToGallery(galleryTarget, [image])
              : insertImage
          }
          onPickMany={
            galleryTarget !== null
              ? (images) => addImagesToGallery(galleryTarget, images)
              : insertGalleryFromPicker
          }
          onClose={() => {
            setImagePickerOpen(false);
            setGalleryTarget(null);
          }}
        />
      )}

      {uploadError && <p className="mb-2 text-xs text-red-700">{uploadError}</p>}

      {state.mermaidSource !== null && <MermaidPreview source={state.mermaidSource} />}

      <GalleryAddContext.Provider value={setGalleryTarget}>
        <EditorContent editor={editor} />
      </GalleryAddContext.Provider>
      {mentionMenu}

      {linkModal && (
        <LinkModal
          initial={linkModal.initial}
          editing={linkModal.editing}
          onSave={handleLinkSave}
          onRemove={handleLinkRemove}
          onClose={() => setLinkModal(null)}
        />
      )}

      {noteModal && onNotesChange && (
        <NoteModal
          initial={
            noteModal.mode === "edit" ? notes.find((n) => n.idx === noteModal.idx) : undefined
          }
          onSave={handleNoteModalSave}
          onClose={() => setNoteModal(null)}
        />
      )}

      {onNotesChange && notes.length > 0 && (
        <div className="mt-8 border-t border-border pt-4">
          <p className="mb-2 text-xs uppercase tracking-wide text-muted">{t("footnotesTitle")}</p>
          <ul className="space-y-2">
            {[...notes]
              .sort((a, b) => a.idx - b.idx)
              .map((note) => {
                const hasDetails = Boolean(
                  note.title || note.author || note.kind || note.source || note.issued || note.isbn || note.doi || note.url || note.page
                );
                return (
                  <li key={note.idx} className="flex items-start gap-2">
                    <span className="mt-2 w-5 shrink-0 text-right text-xs text-muted">{note.idx}.</span>
                    <textarea
                      value={note.content}
                      maxLength={MAX_NOTE_LENGTH}
                      rows={2}
                      onChange={(e) => updateNote(note.idx, e.target.value)}
                      className="flex-1 rounded-md border border-border bg-background px-2 py-1.5 text-sm text-foreground"
                    />
                    <div className="mt-1 flex shrink-0 flex-col items-end gap-1 text-xs">
                      <button
                        type="button"
                        onClick={() => openEditNoteModal(note.idx)}
                        className={hasDetails ? "font-medium text-primary" : "text-muted hover:text-foreground"}
                        title={hasDetails ? t("noteHasDetails") : undefined}
                      >
                        {t("editDetails")}
                        {hasDetails ? " ●" : ""}
                      </button>
                      <button
                        type="button"
                        onClick={() => removeNote(note.idx)}
                        className="text-muted hover:text-foreground"
                      >
                        {t("remove")}
                      </button>
                    </div>
                  </li>
                );
              })}
          </ul>
          <p className="mt-2 text-xs text-muted">{t("footnoteHint")}</p>
        </div>
      )}
    </div>
  );
}
