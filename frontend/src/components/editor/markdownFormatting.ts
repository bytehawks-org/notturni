import CodeBlock from "@tiptap/extension-code-block";
import { Heading } from "@tiptap/extension-heading";
import { Paragraph } from "@tiptap/extension-paragraph";
import { TextAlign } from "@tiptap/extension-text-align";
import { Underline } from "@tiptap/extension-underline";

import { codeBlockMarkdownPlugin, textAlignMarkdownPlugin, underlineMarkdownPlugin } from "@/lib/markdown-format-extensions";

/** Underline. StarterKit already includes it in the schema. `underline: false`
 * turns it off there, so this `.extend()` can replace it. The pattern is the same as
 * `ImageExtension.extend()` in RichTextEditor.tsx. However, `tiptap-markdown` 0.9.0 has no
 * default serialization for this mark. Without the `addStorage` below, underlined text
 * disappeared silently on save. The mark stayed in the editor state but never reached the
 * saved Markdown. Syntax is `++text++`. See lib/markdown-format-extensions.ts. */
export const UnderlineMark = Underline.extend({
  addStorage() {
    return {
      markdown: {
        serialize: {
          open: "++",
          close: "++",
          expelEnclosingWhitespace: true,
        },
        parse: {
          setup: underlineMarkdownPlugin,
        },
      },
    };
  },
});

/** Text alignment (left, center, right) for paragraphs and headings.
 * `TextAlignExtension` below injects the `textAlign` attribute. It uses the same
 * mechanism as the official package (`addGlobalAttributes`). That mechanism already
 * reads and writes `style="text-align: ..."` in HTML. This code only extends
 * `Paragraph` and `Heading`, to teach `tiptap-markdown` to *save* the attribute,
 * because `defaultMarkdownSerializer` does not know it. The marker is `{: .center}`
 * at the end of the block. See lib/markdown-format-extensions.ts. */
export const ParagraphNode = Paragraph.extend({
  addStorage() {
    return {
      markdown: {
        // eslint-disable-next-line @typescript-eslint/no-explicit-any -- MarkdownSerializerState is not typed by tiptap-markdown
        serialize: (state: any, node: any) => {
          state.renderInline(node);
          if (node.attrs.textAlign && node.attrs.textAlign !== "left") {
            state.ensureNewLine();
            state.write(`{: .${node.attrs.textAlign}}`);
          }
          state.closeBlock(node);
        },
        parse: {
          setup: textAlignMarkdownPlugin,
        },
      },
    };
  },
});

/** Indentation inserted by Tab in a code block. */
const CODE_INDENT = "  ";

/** Code block with a language and syntax highlighting. It extends the official TipTap
 * `CodeBlock`. This replaces the default one that `tiptap-markdown` injects. The principle
 * is the same as `HeadingNode`, `ParagraphNode` and `UnderlineMark` above. An extension
 * with the same name, registered later in the list in `RichTextEditor.tsx`, wins over the
 * default version. The language is the standard ```` ```lang ```` fence. Line numbers
 * (the author chooses them) are a non-CommonMark extension. They are the second word of the
 * info string (```` ```python line-numbers ````). The public renderer (lib/markdown.ts)
 * uses the same `codeBlockMarkdownPlugin` to recognize them in HTML (`data-line-numbers`
 * on the `<pre>`). This code reads them in `parseHTML`. */
export const CodeBlockNode = CodeBlock.extend({
  // Tab indents inside a code block instead of moving the focus out of the editor (the text typed next was lost).
  // Outside a code block the keys keep their default behaviour, so keyboard users can still leave the editor.
  addKeyboardShortcuts() {
    return {
      ...this.parent?.(),
      Tab: ({ editor }) => {
        if (!editor.isActive(this.name)) return false;
        // insertText, not insertContent: a string goes through the HTML parser, which drops the spaces
        return editor.commands.command(({ tr }) => {
          tr.insertText(CODE_INDENT);
          return true;
        });
      },
      "Shift-Tab": ({ editor }) => {
        if (!editor.isActive(this.name)) return false;
        const { $from, empty } = editor.state.selection;
        if (!empty) return true;
        const lineStart = $from.parent.textContent.lastIndexOf("\n", $from.parentOffset - 1) + 1;
        const line = $from.parent.textContent.slice(lineStart);
        const remove = line.startsWith(CODE_INDENT) ? CODE_INDENT.length : line.startsWith(" ") ? 1 : 0;
        if (remove === 0) return true;
        const from = $from.start() + lineStart;
        return editor.commands.deleteRange({ from, to: from + remove });
      },
    };
  },
  addAttributes() {
    return {
      ...this.parent?.(),
      lineNumbers: {
        default: false,
        parseHTML: (element: HTMLElement) => element.hasAttribute("data-line-numbers"),
        renderHTML: (attributes: { lineNumbers?: boolean }) =>
          attributes.lineNumbers ? { "data-line-numbers": "" } : {},
      },
    };
  },
  addStorage() {
    return {
      markdown: {
        // eslint-disable-next-line @typescript-eslint/no-explicit-any -- MarkdownSerializerState is not typed by tiptap-markdown
        serialize: (state: any, node: any) => {
          const info = [node.attrs.language || "", node.attrs.lineNumbers ? "line-numbers" : ""]
            .filter(Boolean)
            .join(" ");
          state.write("```" + info + "\n");
          state.text(node.textContent, false);
          state.ensureNewLine();
          state.write("```");
          state.closeBlock(node);
        },
        parse: {
          // eslint-disable-next-line @typescript-eslint/no-explicit-any -- MarkdownIt is not typed by tiptap-markdown here
          setup: (markdownit: any) => {
            markdownit.set({ languageClassPrefix: "language-", langPrefix: "language-" });
            codeBlockMarkdownPlugin(markdownit);
          },
          // Same cleanup as the default CodeBlock in tiptap-markdown. Without it, a line
          // break before `</code></pre>` would end up inside the block text. Each
          // editor → markdown → editor round would add an empty line.
          updateDOM: (element: HTMLElement) => {
            element.innerHTML = element.innerHTML.replace(/\n<\/code><\/pre>/g, "</code></pre>");
          },
        },
      },
    };
  },
});

export const HeadingNode = Heading.extend({
  addStorage() {
    return {
      markdown: {
        // eslint-disable-next-line @typescript-eslint/no-explicit-any -- MarkdownSerializerState is not typed by tiptap-markdown
        serialize: (state: any, node: any) => {
          state.write(state.repeat("#", node.attrs.level) + " ");
          state.renderInline(node, false);
          if (node.attrs.textAlign && node.attrs.textAlign !== "left") {
            state.write(` {: .${node.attrs.textAlign}}`);
          }
          state.closeBlock(node);
        },
        parse: {
          setup: textAlignMarkdownPlugin,
        },
      },
    };
  },
});

export const TextAlignExtension = TextAlign.configure({
  types: ["heading", "paragraph"],
});
