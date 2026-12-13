import { Editor } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import { afterEach, describe, expect, it } from "vitest";

import { CodeBlockNode } from "./markdownFormatting";

let editor: Editor | null = null;
afterEach(() => editor?.destroy());

function make(html: string): Editor {
  editor = new Editor({ extensions: [StarterKit.configure({ codeBlock: false }), CodeBlockNode], content: html });
  return editor;
}

describe("code block keys", () => {
  it("Tab indents inside a code block and Shift-Tab removes the indentation", () => {
    const e = make("<pre><code>if (a) {\nb();</code></pre>");
    // cursor at the start of the second line
    e.commands.setTextSelection(1 + "if (a) {\n".length);
    expect(e.commands.keyboardShortcut("Tab")).toBe(true);
    expect(e.state.doc.textContent).toBe("if (a) {\n  b();");
    e.commands.keyboardShortcut("Shift-Tab");
    expect(e.state.doc.textContent).toBe("if (a) {\nb();");
  });

  it("leaves Tab to the browser outside a code block", () => {
    const e = make("<p>testo</p>");
    e.commands.setTextSelection(2);
    e.commands.keyboardShortcut("Tab");
    expect(e.state.doc.textContent).toBe("testo");
  });
});
