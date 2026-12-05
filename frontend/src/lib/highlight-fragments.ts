"use client";

const HIGHLIGHT_CLASS = "fragment-highlight";

/** Same normalization as the server side (app/domain/fragments.py):
 * white spaces collapsed to one, edges trimmed. Use it both on the text
 * selected by the user before saving, and as the base for the in-page search
 * of an already saved fragment. */
export function normalizeFragmentText(text: string): string {
  return text.replace(/\s+/g, " ").trim();
}

interface TextNodeSpan {
  node: Text;
  start: number;
  end: number;
}

function collectTextNodes(root: HTMLElement): { nodes: TextNodeSpan[]; fullText: string } {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      // An already highlighted fragment must not be considered again as a source of
      // text to match. Otherwise it would create false matches and nesting.
      let el = node.parentElement;
      while (el && el !== root) {
        if (el.classList.contains(HIGHLIGHT_CLASS)) return NodeFilter.FILTER_REJECT;
        el = el.parentElement;
      }
      return NodeFilter.FILTER_ACCEPT;
    },
  });

  const nodes: TextNodeSpan[] = [];
  let offset = 0;
  let current: Node | null = walker.nextNode();
  while (current) {
    const text = current as Text;
    nodes.push({ node: text, start: offset, end: offset + text.data.length });
    offset += text.data.length;
    current = walker.nextNode();
  }
  return { nodes, fullText: nodes.map((n) => n.node.data).join("") };
}

function locate(nodes: TextNodeSpan[], pos: number): { node: Text; offset: number } | null {
  for (const span of nodes) {
    if (pos <= span.end) return { node: span.node, offset: pos - span.start };
  }
  return null;
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** The normalized text (spaces already collapsed to one) must be compared with
 * the "raw" text of the DOM nodes. There, one space in the Markdown source can
 * be a line break or several consecutive spaces. So each space of the normalized text
 * becomes `\s+` in the search pattern. */
function toMatcher(normalizedText: string): RegExp {
  const words = normalizedText.split(" ").filter(Boolean).map(escapeRegExp);
  return new RegExp(words.join("\\s+"));
}

/** Searches and highlights (with <mark class="fragment-highlight">) the fragments already
 * saved by the user on this post, on every read. This happens regardless of
 * whether the reader came from the collection page. The search matches text
 * (not a saved offset). It tolerates small differences in white space. A fragment that can no
 * longer be found (for example, the post was edited by the author after saving) is simply
 * not highlighted again. No errors are raised.
 *
 * Known limit: a saved selection that crosses two blocks (for example two
 * separate paragraphs) may not be highlighted again. The text nodes here are
 * concatenated without a separator at block boundaries. In contrast, `Selection.toString()`
 * (used at save time) inserts a line break at that point. It does not affect saving, only the
 * re-highlighting in edge cases. */
export function highlightFragments(root: HTMLElement, fragments: { id: string; text: string }[]): void {
  if (fragments.length === 0) return;
  const { nodes, fullText } = collectTextNodes(root);
  if (nodes.length === 0) return;

  const claimed: { start: number; end: number }[] = [];
  const toWrap: { id: string; start: number; end: number }[] = [];

  for (const fragment of fragments) {
    const normalized = normalizeFragmentText(fragment.text);
    if (!normalized) continue;
    const match = toMatcher(normalized).exec(fullText);
    if (!match) continue;
    const start = match.index;
    const end = start + match[0].length;
    if (claimed.some((c) => start < c.end && end > c.start)) continue;
    claimed.push({ start, end });
    toWrap.push({ id: fragment.id, start, end });
  }

  // From the end of the text toward the start: wrapping a range can
  // split the text node inside it (Range.extractContents), but it
  // only affects that point onward. The references computed above for the
  // earlier ranges (smaller offsets, never overlapping) remain valid.
  toWrap.sort((a, b) => b.start - a.start);

  for (const { id, start, end } of toWrap) {
    const from = locate(nodes, start);
    const to = locate(nodes, end);
    if (!from || !to) continue;

    const range = document.createRange();
    range.setStart(from.node, from.offset);
    range.setEnd(to.node, to.offset);

    const mark = document.createElement("mark");
    mark.className = HIGHLIGHT_CLASS;
    mark.dataset.fragmentId = id;
    mark.appendChild(range.extractContents());
    range.insertNode(mark);
  }
}

/** Ids of the already highlighted fragments that the current selection touches, even
 * only partly. It is used to offer "Rimuovi frammento" instead of "Salva
 * frammento" in the context menu when the user selects a text that is already
 * saved. */
export function findOverlappingFragmentIds(root: HTMLElement, range: Range): string[] {
  const marks = root.querySelectorAll<HTMLElement>(`mark.${HIGHLIGHT_CLASS}`);
  const ids = new Set<string>();
  marks.forEach((mark) => {
    if (range.intersectsNode(mark) && mark.dataset.fragmentId) ids.add(mark.dataset.fragmentId);
  });
  return [...ids];
}

/** Removes the highlight of a removed fragment. Its text goes back to a
 * plain text node. It is available again for a future search, if the
 * fragment is saved again. */
export function unwrapFragmentMark(root: HTMLElement, fragmentId: string): void {
  const mark = root.querySelector<HTMLElement>(`mark.${HIGHLIGHT_CLASS}[data-fragment-id="${fragmentId}"]`);
  if (!mark) return;
  const parent = mark.parentNode;
  if (!parent) return;
  while (mark.firstChild) parent.insertBefore(mark.firstChild, mark);
  parent.removeChild(mark);
  parent.normalize();
}
