"use client";

import { NodeViewContent, NodeViewWrapper, ReactNodeViewRenderer, type NodeViewProps } from "@tiptap/react";
import { useTranslations } from "next-intl";
import { useEffect, useId, useRef, useState } from "react";

const COPIED_RESET_MS = 2000;

/** Suggestions of the language field. The field stays free text: any language Shiki knows is highlighted. */
export const CODE_LANGUAGES = [
  "bash",
  "shell",
  "powershell",
  "python",
  "rust",
  "go",
  "javascript",
  "typescript",
  "tsx",
  "json",
  "yaml",
  "toml",
  "ini",
  "sql",
  "php",
  "java",
  "kotlin",
  "c",
  "cpp",
  "csharp",
  "html",
  "css",
  "xml",
  "markdown",
  "dockerfile",
  "nginx",
  "diff",
  "mermaid",
] as const;

/** Fence-safe language name: lower case, no spaces (the second word of the info string is `line-numbers`). */
export function normalizeCodeLanguage(value: string): string | null {
  const cleaned = value.trim().toLowerCase().replace(/[^a-z0-9+#._-]/g, "");
  return cleaned === "" ? null : cleaned;
}

/** Node view of the code block: a bar inside the block with the language, the line numbers and a copy button.
 * The language is a local draft committed on blur or Enter: the old toolbar field updated the node and gave
 * the focus back to the editor on every key, so a name could not be typed. */
export function CodeBlockNodeView({ node, updateAttributes, editor, getPos }: NodeViewProps) {
  const t = useTranslations("RichTextEditor");
  const listId = useId();
  const language = (node.attrs.language as string | null) ?? "";
  const lineNumbers = Boolean(node.attrs.lineNumbers);
  const [draft, setDraft] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const resetTimer = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(resetTimer.current), []);

  const editable = editor.isEditable;
  const lineCount = node.textContent.split("\n").length;

  function commit(value: string) {
    setDraft(null);
    const next = normalizeCodeLanguage(value);
    if (next !== (language || null)) updateAttributes({ language: next });
  }

  function focusCode() {
    const pos = getPos();
    if (pos !== undefined) editor.chain().focus(pos + 1).run();
  }

  function copy() {
    navigator.clipboard
      .writeText(node.textContent)
      .then(() => {
        setCopied(true);
        window.clearTimeout(resetTimer.current);
        resetTimer.current = window.setTimeout(() => setCopied(false), COPIED_RESET_MS);
      })
      .catch(() => undefined);
  }

  return (
    <NodeViewWrapper className="code-block-editor" data-language={language || undefined}>
      <div className="code-block-editor__bar" contentEditable={false}>
        <input
          type="text"
          list={listId}
          value={draft ?? language}
          disabled={!editable}
          onFocus={() => setDraft(language)}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={(e) => commit(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              commit(e.currentTarget.value);
              focusCode();
            } else if (e.key === "Escape") {
              e.preventDefault();
              setDraft(null);
              focusCode();
            }
          }}
          placeholder={t("codeBlockLanguagePlaceholder")}
          title={t("codeBlockLanguageTitle")}
          aria-label={t("codeBlockLanguageLabel")}
          spellCheck={false}
          autoComplete="off"
          className="code-block-editor__language"
        />
        <datalist id={listId}>
          {CODE_LANGUAGES.map((lang) => (
            <option key={lang} value={lang} />
          ))}
        </datalist>
        <span className="code-block-editor__spacer" />
        <button
          type="button"
          className="code-block-editor__button"
          aria-pressed={lineNumbers}
          disabled={!editable}
          title={t("codeBlockLineNumbers")}
          onClick={() => updateAttributes({ lineNumbers: !lineNumbers })}
        >
          <span aria-hidden="true">#</span>
          <span className="sr-only">{t("codeBlockLineNumbers")}</span>
        </button>
        <button
          type="button"
          className="code-block-editor__button"
          data-copied={copied ? "true" : undefined}
          title={copied ? t("codeBlockCopied") : t("codeBlockCopy")}
          onClick={copy}
        >
          {copied ? t("codeBlockCopied") : t("codeBlockCopy")}
        </button>
      </div>
      <pre className="code-block-editor__pre" data-line-numbers={lineNumbers ? "" : undefined}>
        {lineNumbers && (
          <span className="code-block-editor__gutter" contentEditable={false} aria-hidden="true">
            {Array.from({ length: lineCount }, (_, i) => i + 1).join("\n")}
          </span>
        )}
        <NodeViewContent<"code"> as="code" className={language ? `language-${language}` : undefined} />
      </pre>
    </NodeViewWrapper>
  );
}

export function codeBlockNodeView() {
  return ReactNodeViewRenderer(CodeBlockNodeView);
}
