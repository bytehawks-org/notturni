import type MarkdownItCtor from "markdown-it";

type MarkdownIt = InstanceType<typeof MarkdownItCtor>;

/**
 * Non-CommonMark syntax, shared between the editor (`tiptap-markdown`, via
 * `parse.setup` on the extensions in components/editor/markdownFormatting.ts)
 * and the public renderer (`src/lib/markdown.ts`): `++text++` for
 * underline, `{: .left|.center|.right}` at the end of a paragraph/heading for
 * alignment. These were chosen on purpose instead of enabling `html: true`
 * in markdown-it. The saved Markdown can also come from direct calls
 * to the API, which are not trusted (see the comment on `renderer` in markdown.ts). Both
 * the editor and the public renderer keep `html: false`. These two
 * syntaxes remain the only ways to produce that markup, with a fixed and
 * known output (never free text from the user).
 *
 * Each function is idempotent (guard on `md`): `tiptap-markdown` calls
 * `parse.setup` on every `parse()`, not only when the `markdown-it`
 * instance is created.
 */

// Same signature as rules_inline/strikethrough.ts in markdown-it (marker `~`,
// tag `s`). Here the marker is `+` and the tag is `u`. See the explanation above for
// why `html: true` plus a hand-written `<u>` is not used.
export function underlineMarkdownPlugin(md: MarkdownIt): void {
  const flagged = md as unknown as { __notturniUnderlineInstalled?: boolean };
  if (flagged.__notturniUnderlineInstalled) return;
  flagged.__notturniUnderlineInstalled = true;

  const PLUS = 0x2b; // '+'

  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- StateInline is not typed by the markdown-it .d.ts files
  function tokenize(state: any, silent: boolean): boolean {
    const start = state.pos;
    if (silent || state.src.charCodeAt(start) !== PLUS) return false;

    const scanned = state.scanDelims(state.pos, true);
    let len = scanned.length;
    if (len < 2) return false;

    let token;
    if (len % 2) {
      token = state.push("text", "", 0);
      token.content = "+";
      len--;
    }
    for (let i = 0; i < len; i += 2) {
      token = state.push("text", "", 0);
      token.content = "++";
      state.delimiters.push({
        marker: PLUS,
        length: 0,
        token: state.tokens.length - 1,
        end: -1,
        open: scanned.can_open,
        close: scanned.can_close,
      });
    }
    state.pos += scanned.length;
    return true;
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- see above
  function postProcessPairs(state: any, delimiters: any[]): void {
    const loneMarkers: number[] = [];
    for (let i = 0; i < delimiters.length; i++) {
      const startDelim = delimiters[i];
      if (startDelim.marker !== PLUS || startDelim.end === -1) continue;
      const endDelim = delimiters[startDelim.end];

      const openToken = state.tokens[startDelim.token];
      openToken.type = "underline_open";
      openToken.tag = "u";
      openToken.nesting = 1;
      openToken.markup = "++";
      openToken.content = "";

      const closeToken = state.tokens[endDelim.token];
      closeToken.type = "underline_close";
      closeToken.tag = "u";
      closeToken.nesting = -1;
      closeToken.markup = "++";
      closeToken.content = "";

      const beforeClose = state.tokens[endDelim.token - 1];
      if (beforeClose.type === "text" && beforeClose.content === "+") {
        loneMarkers.push(endDelim.token - 1);
      }
    }
    while (loneMarkers.length) {
      const i = loneMarkers.pop() as number;
      let j = i + 1;
      while (j < state.tokens.length && state.tokens[j].type === "underline_close") j++;
      j--;
      if (i !== j) {
        const tmp = state.tokens[j];
        state.tokens[j] = state.tokens[i];
        state.tokens[i] = tmp;
      }
    }
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- see above
  function postProcess(state: any): void {
    postProcessPairs(state, state.delimiters);
    const tokensMeta = state.tokens_meta;
    for (let curr = 0; curr < tokensMeta.length; curr++) {
      const delimiters = tokensMeta[curr]?.delimiters;
      if (delimiters) postProcessPairs(state, delimiters);
    }
  }

  md.inline.ruler.before("emphasis", "underline", tokenize);
  md.inline.ruler2.before("emphasis", "underline", postProcess);
}

/** Code blocks with a language and syntax highlighting (block
 * "syntax highlighting"). Standard syntax ```` ```lang ```` (`lang` is
 * already the only thing markdown-it uses for the `language-*` class. The rest
 * of the info string after the first space is ignored by default), plus
 * a non-CommonMark extension: the token `line-numbers` as the second word
 * of the info string (```` ```python line-numbers ````). It turns on line numbering
 * at the author's choice. It is encoded as the `data-line-numbers` attribute
 * on the rendered `<pre>`. It is read both by the public renderer
 * (src/lib/markdown.ts, which then passes it to Shiki/CSS) and by the
 * editor (CodeBlockNode in components/editor/markdownFormatting.ts). The
 * principle is the same as the `parse.setup` of underline/textAlign above. */
export function codeBlockMarkdownPlugin(md: MarkdownIt): void {
  const flagged = md as unknown as { __notturniCodeBlockInstalled?: boolean };
  if (flagged.__notturniCodeBlockInstalled) return;
  flagged.__notturniCodeBlockInstalled = true;

  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- Renderer/Token are not typed by the markdown-it .d.ts files used here
  const defaultFence = md.renderer.rules.fence as any;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- see above
  md.renderer.rules.fence = (tokens: any[], idx: number, options: any, env: any, slf: any) => {
    const token = tokens[idx];
    const info = token.info ? md.utils.unescapeAll(token.info).trim() : "";
    const hasLineNumbers = /(^|\s)line-numbers(\s|$)/.test(info);
    const html: string = defaultFence(tokens, idx, options, env, slf);
    return hasLineNumbers ? html.replace("<pre", '<pre data-line-numbers=""') : html;
  };
}

const ALIGN_MARKER_RE = /\{:\s*\.(left|center|right)\}\s*$/;

export function textAlignMarkdownPlugin(md: MarkdownIt): void {
  const flagged = md as unknown as { __notturniAlignInstalled?: boolean };
  if (flagged.__notturniAlignInstalled) return;
  flagged.__notturniAlignInstalled = true;

  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- StateCore is not typed by the markdown-it .d.ts files
  md.core.ruler.after("inline", "notturni_text_align", (state: any) => {
    const tokens = state.tokens;
    for (let i = 0; i < tokens.length; i++) {
      const open = tokens[i];
      if (open.type !== "paragraph_open" && open.type !== "heading_open") continue;
      const inline = tokens[i + 1];
      if (!inline || inline.type !== "inline") continue;
      const children = inline.children;
      if (!children || children.length === 0) continue;
      const last = children[children.length - 1];
      if (last.type !== "text") continue;

      const match = ALIGN_MARKER_RE.exec(last.content);
      if (!match) continue;

      const align = match[1];
      const remaining = last.content.slice(0, match.index).replace(/\s+$/, "");
      if (remaining) {
        last.content = remaining;
      } else {
        children.pop();
        const prev = children[children.length - 1];
        if (prev && prev.type === "softbreak") children.pop();
      }
      open.attrSet("style", `text-align: ${align}`);
    }
  });
}
