import { act, fireEvent, screen } from "@testing-library/react";
import type { NodeViewProps } from "@tiptap/react";
import { describe, expect, it, vi } from "vitest";

import { renderWithIntl } from "@/test/render";

import { CodeBlockNodeView, normalizeCodeLanguage } from "./CodeBlockNodeView";

function setup(attrs: { language?: string | null; lineNumbers?: boolean }, text = "a\nb\nc") {
  const updateAttributes = vi.fn();
  const run = vi.fn();
  const focus = vi.fn(() => ({ run }));
  const props = {
    node: { attrs: { language: null, lineNumbers: false, ...attrs }, textContent: text },
    updateAttributes,
    getPos: () => 4,
    editor: { isEditable: true, chain: () => ({ focus }) },
    selected: false,
  } as unknown as NodeViewProps;
  const view = renderWithIntl(<CodeBlockNodeView {...props} />);
  return { updateAttributes, focus, view };
}

describe("normalizeCodeLanguage", () => {
  it("lowers the case and drops spaces, so the fence info string keeps its meaning", () => {
    expect(normalizeCodeLanguage("  Bash ")).toBe("bash");
    expect(normalizeCodeLanguage("c sharp")).toBe("csharp");
    expect(normalizeCodeLanguage("C++")).toBe("c++");
    expect(normalizeCodeLanguage("   ")).toBeNull();
  });
});

describe("CodeBlockNodeView", () => {
  it("keeps the typed language as a draft and saves it on blur", () => {
    const { updateAttributes } = setup({});
    const input = screen.getByRole("combobox", { name: "Code block language" });
    input.focus();
    fireEvent.focus(input);
    for (const value of ["b", "ba", "bas", "bash"]) fireEvent.change(input, { target: { value } });
    // no node update while typing: the old toolbar field gave the focus back to the editor on every key
    expect(updateAttributes).not.toHaveBeenCalled();
    expect(input).toHaveValue("bash");
    fireEvent.blur(input);
    expect(updateAttributes).toHaveBeenCalledWith({ language: "bash" });
  });

  it("Enter saves the language and returns to the code", () => {
    const { updateAttributes, focus } = setup({ language: "sql" });
    const input = screen.getByRole("combobox", { name: "Code block language" });
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "Python" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(updateAttributes).toHaveBeenCalledWith({ language: "python" });
    expect(focus).toHaveBeenCalledWith(5);
  });

  it("does not update the node when the language is unchanged", () => {
    const { updateAttributes } = setup({ language: "rust" });
    const input = screen.getByRole("combobox", { name: "Code block language" });
    fireEvent.focus(input);
    fireEvent.blur(input);
    expect(updateAttributes).not.toHaveBeenCalled();
  });

  it("toggles the line numbers and shows one number per line", () => {
    const { updateAttributes, view } = setup({ lineNumbers: true });
    const toggle = screen.getByRole("button", { name: "Line numbers" });
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(view.container.querySelector(".code-block-editor__gutter")?.textContent).toBe("1\n2\n3");
    fireEvent.click(toggle);
    expect(updateAttributes).toHaveBeenCalledWith({ lineNumbers: false });
  });

  it("copies the whole block", async () => {
    const writeText = vi.fn(() => Promise.resolve());
    Object.assign(navigator, { clipboard: { writeText } });
    setup({ language: "bash" }, "echo 1\necho 2");
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    });
    expect(writeText).toHaveBeenCalledWith("echo 1\necho 2");
    expect(screen.getByRole("button", { name: "Copied" })).toBeInTheDocument();
  });
});
